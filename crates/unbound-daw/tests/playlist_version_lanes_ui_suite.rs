mod views {
    pub use unbound_daw::views::studio_theme;
    #[path = "../src/views/playlist_version_lanes_ui/mod.rs"]
    pub mod playlist_version_lanes_ui;
}

use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use views::playlist_version_lanes_ui::copy::{
    COPY_CLONED_SUFFIX, COPY_FOOTER_HINT, COPY_NO_DIFF, COPY_PIN_ACTION,
    COPY_TOTAL_VERSIONS_LEAD, COPY_TOTAL_VERSIONS_TAIL, COPY_UNPIN_ACTION, UI_COPY_CATALOG,
    format_diff_counts_zh, format_track_meta_zh, ui_copy_entries,
};
use views::playlist_version_lanes_ui::{
    MAX_VERSION_LANES_PRIMITIVES, MAX_VISIBLE_VERSION_ROWS, VersionLaneRow, VersionLanesAction,
    VersionLanesRect, VersionLanesThemeColors, VersionLanesViewState,
    build_version_lanes_draw_commands, build_version_lanes_layout, handle_version_lanes_click,
};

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
    state.selected_version_id = state.rows.first().map(|row| row.version_id);
    state
}

fn standard_bounds() -> VersionLanesRect {
    VersionLanesRect::new(0.0, 0.0, 640.0, 680.0)
}

fn fail_with(message: &str) {
    assert!(message.is_empty(), "{message}");
}

fn is_simplified_chinese_only_copy(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().all(|ch| !ch.is_ascii_alphabetic())
}

#[test]
fn all_four_daw_themes_have_distinct_tokens_and_transparent_none() {
    let dark = VersionLanesThemeColors::for_theme(DawThemeId::Dark);
    let light = VersionLanesThemeColors::for_theme(DawThemeId::Light);
    let warm = VersionLanesThemeColors::for_theme(DawThemeId::WarmAnalog);
    let hc = VersionLanesThemeColors::for_theme(DawThemeId::HighContrast);

    assert_eq!(dark.theme_id, DawThemeId::Dark);
    assert_eq!(light.theme_id, DawThemeId::Light);
    assert_eq!(warm.theme_id, DawThemeId::WarmAnalog);
    assert_eq!(hc.theme_id, DawThemeId::HighContrast);

    assert_ne!(dark.panel_bg, light.panel_bg);
    assert_ne!(dark.panel_bg, warm.panel_bg);
    assert_ne!(light.panel_bg, warm.panel_bg);
    assert_ne!(dark.border_strong, hc.border_strong);
    assert_ne!(dark.card_bg, light.card_bg);
    assert_ne!(dark.text_primary, light.text_primary);

    let all_colors = [dark, light, warm, hc];
    let mut state = sample_state(6);
    assert_eq!(DawThemeId::ALL.len(), 4);
    for colors in &all_colors {
        assert_eq!(colors.transparent, Draw2dColor::Token(Token::NONE));
        let theme = colors.theme_id;
        assert!(DawThemeId::ALL.contains(&theme));
        assert_eq!(VersionLanesThemeColors::for_theme_index(theme.index()), *colors);
        state.active_theme_index = theme.index();
        assert_eq!(state.active_theme_id(), theme);

        let (cmds, stats) = build_version_lanes_draw_commands(standard_bounds(), &state);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
        assert!(cmds.iter().any(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                *fill == Draw2dColor::Token(Token::NONE)
                    || *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        }));
        assert!(cmds.iter().any(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, .. } => *fill == colors.panel_bg,
            _ => false,
        }));
    }

    assert_eq!(VersionLanesThemeColors::for_theme_index(999), dark);
    state.active_theme_index = 999;
    assert_eq!(state.active_theme_id(), DawThemeId::Dark);
}

#[test]
fn scroll_window_clips_to_twelve_rows_and_clamps_bounds() {
    assert_eq!(MAX_VISIBLE_VERSION_ROWS, 12);

    let mut short_state = sample_state(5);
    short_state.scroll_offset = 4;
    assert_eq!(short_state.clamped_scroll_offset(), 0);
    assert_eq!(short_state.visible_rows().len(), 5);

    let mut exact_state = sample_state(12);
    exact_state.scroll_offset = 3;
    assert_eq!(exact_state.clamped_scroll_offset(), 0);
    assert_eq!(exact_state.visible_rows().len(), 12);

    let mut long_state = sample_state(24);
    long_state.scroll_offset = 0;
    let (rects_top, stats_top) = build_version_lanes_layout(standard_bounds(), &long_state);
    assert_eq!(stats_top.visible_row_count, 12);
    assert!(stats_top.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
    assert_eq!(rects_top.len(), 2 + 12 * 4);
    assert_eq!(long_state.visible_rows().first().map(|r| r.version_id), Some(1));
    assert_eq!(long_state.visible_rows().last().map(|r| r.version_id), Some(12));

    long_state.scroll_offset = 5;
    let (_, stats_mid) = build_version_lanes_layout(standard_bounds(), &long_state);
    assert_eq!(stats_mid.visible_row_count, 12);
    assert_eq!(long_state.visible_rows().first().map(|r| r.version_id), Some(6));
    assert_eq!(long_state.visible_rows().last().map(|r| r.version_id), Some(17));

    long_state.scroll_offset = usize::MAX;
    let (_, stats_end) = build_version_lanes_layout(standard_bounds(), &long_state);
    assert_eq!(stats_end.visible_row_count, 12);
    assert_eq!(long_state.clamped_scroll_offset(), 12);
    assert_eq!(long_state.visible_rows().first().map(|r| r.version_id), Some(13));
    assert_eq!(long_state.visible_rows().last().map(|r| r.version_id), Some(24));
}

#[test]
fn badge_counts_match_row_flags_across_scroll_and_narrow_layouts() {
    let mut state = VersionLanesViewState::new("贝斯轨");
    state.rows.push(make_row(1, true, true, 1, 0, 0));
    state.rows.push(make_row(2, true, false, 0, 1, 0));
    state.rows.push(make_row(3, false, true, 0, 0, 1));
    state.rows.push(make_row(4, false, false, 0, 0, 0));

    assert_eq!(state.rows[0].badge_count(), 2);
    assert_eq!(state.rows[1].badge_count(), 1);
    assert_eq!(state.rows[2].badge_count(), 1);
    assert_eq!(state.rows[3].badge_count(), 0);

    let (_, stats) = build_version_lanes_layout(standard_bounds(), &state);
    assert_eq!(stats.visible_row_count, 4);
    assert_eq!(stats.badge_count, 4);

    let (_, narrow_stats) =
        build_version_lanes_layout(VersionLanesRect::new(0.0, 0.0, 180.0, 400.0), &state);
    assert_eq!(narrow_stats.badge_count, 4);
    assert!(narrow_stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);

    let mut scrolled = sample_state(18);
    scrolled.scroll_offset = 6;
    let wanted_badges: usize = scrolled.visible_rows().iter().map(VersionLaneRow::badge_count).sum();
    let (_, scrolled_stats) = build_version_lanes_layout(standard_bounds(), &scrolled);
    assert_eq!(scrolled_stats.badge_count, wanted_badges);
}

#[test]
fn pointer_hit_testing_resolves_buttons_rows_scroll_and_bounds() {
    let bounds = standard_bounds();
    let mut state = sample_state(16);
    state.scroll_offset = 2;

    let (rects, _) = build_version_lanes_layout(bounds.clone(), &state);
    assert_eq!(rects.len(), 2 + MAX_VISIBLE_VERSION_ROWS * 4);

    let Some(clone_rect) = rects.get(1) else {
        fail_with("缺少复制按钮矩形");
        return;
    };
    assert_eq!(
        handle_version_lanes_click(
            bounds.clone(),
            &state,
            clone_rect.x + clone_rect.width * 0.5,
            clone_rect.y + clone_rect.height * 0.5,
        ),
        Some(VersionLanesAction::CloneSelected)
    );

    let Some(first_row) = rects.get(2) else {
        fail_with("缺少首个可见行矩形");
        return;
    };
    let Some(first_pin) = rects.get(3) else {
        fail_with("缺少首个固定按钮矩形");
        return;
    };
    let Some(first_switch) = rects.get(4) else {
        fail_with("缺少首个切换按钮矩形");
        return;
    };
    let Some(first_promote) = rects.get(5) else {
        fail_with("缺少首个提升按钮矩形");
        return;
    };

    assert_eq!(
        handle_version_lanes_click(bounds.clone(), &state, first_row.x + 12.0, first_row.y + first_row.height * 0.5),
        Some(VersionLanesAction::SelectRow(3))
    );
    assert_eq!(
        handle_version_lanes_click(bounds.clone(), &state, first_pin.x + first_pin.width * 0.5, first_pin.y + first_pin.height * 0.5),
        Some(VersionLanesAction::TogglePin(3))
    );
    assert_eq!(
        handle_version_lanes_click(bounds.clone(), &state, first_switch.x + first_switch.width * 0.5, first_switch.y + first_switch.height * 0.5),
        Some(VersionLanesAction::SwitchActive(3))
    );
    assert_eq!(
        handle_version_lanes_click(bounds.clone(), &state, first_promote.x + first_promote.width * 0.5, first_promote.y + first_promote.height * 0.5),
        Some(VersionLanesAction::PromoteWindow(3))
    );

    let Some(last_row) = rects.get(2 + (MAX_VISIBLE_VERSION_ROWS - 1) * 4) else {
        fail_with("缺少末个可见行矩形");
        return;
    };
    assert_eq!(
        handle_version_lanes_click(bounds.clone(), &state, last_row.x + 16.0, last_row.y + last_row.height * 0.5),
        Some(VersionLanesAction::SelectRow(14))
    );

    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, -1.0, 20.0), None);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, 641.0, 20.0), None);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, 20.0, -1.0), None);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, 20.0, 681.0), None);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, f32::NAN, 20.0), None);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, 20.0, f32::INFINITY), None);

    let empty_state = VersionLanesViewState::new("空轨道");
    assert_eq!(handle_version_lanes_click(bounds, &empty_state, 100.0, 120.0), None);
}

#[test]
fn diff_bar_segments_follow_exact_counts_and_proportions() {
    let bounds = standard_bounds();
    let colors = VersionLanesThemeColors::for_theme(DawThemeId::Dark);

    let mut zero_state = VersionLanesViewState::new("零差异轨");
    zero_state.rows.push(make_row(1, true, false, 0, 0, 0));
    let (zero_cmds, zero_stats) = build_version_lanes_draw_commands(bounds.clone(), &zero_state);
    assert_eq!(zero_stats.primitive_count, zero_cmds.len());
    let zero_track_count = zero_cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { rect, radii, fill, .. } => {
                (rect.size.y - 6.0).abs() < 0.01
                    && *radii == [3.0; 4]
                    && *fill == colors.diff_track_bg
            }
            _ => false,
        })
        .count();
    let zero_seg_count = zero_cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { rect, radii, .. } => {
                (rect.size.y - 6.0).abs() < 0.01 && *radii == [2.0; 4]
            }
            _ => false,
        })
        .count();
    assert_eq!(zero_track_count, 1);
    assert_eq!(zero_seg_count, 0);

    let mut mix_state = VersionLanesViewState::new("比例差异轨");
    mix_state.rows.push(make_row(1, false, false, 5, 3, 2));
    assert_eq!(mix_state.rows[0].total_diff_count(), 10);
    let (mix_cmds, mix_stats) = build_version_lanes_draw_commands(bounds, &mix_state);
    assert_eq!(mix_stats.primitive_count, mix_cmds.len());
    assert!(mix_stats.primitive_count > zero_stats.primitive_count);

    let Some(track_width) = mix_cmds.iter().find_map(|cmd| match cmd {
        Draw2dCommand::RoundedRect { rect, radii, fill, .. }
            if (rect.size.y - 6.0).abs() < 0.01
                && *radii == [3.0; 4]
                && *fill == colors.diff_track_bg =>
        {
            Some((rect.origin.x, rect.size.x))
        }
        _ => None,
    }) else {
        fail_with("缺少差异条底轨");
        return;
    };

    let segments: Vec<(f32, f32, Draw2dColor)> = mix_cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::RoundedRect { rect, radii, fill, .. }
                if (rect.size.y - 6.0).abs() < 0.01 && *radii == [2.0; 4] =>
            {
                Some((rect.origin.x, rect.size.x, *fill))
            }
            _ => None,
        })
        .collect();

    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].2, colors.diff_added);
    assert_eq!(segments[1].2, colors.diff_removed);
    assert_eq!(segments[2].2, colors.diff_modified);

    let (track_x, bar_w) = track_width;
    assert!((segments[0].0 - track_x).abs() < 0.05);
    assert!((segments[1].0 - (segments[0].0 + segments[0].1)).abs() < 0.05);
    assert!((segments[2].0 - (segments[1].0 + segments[1].1)).abs() < 0.05);
    let total_seg_w = segments[0].1 + segments[1].1 + segments[2].1;
    assert!((total_seg_w - bar_w).abs() < 0.2);

    assert!((segments[0].1 / bar_w - 0.5).abs() < 0.02);
    assert!((segments[1].1 / bar_w - 0.3).abs() < 0.02);
    assert!((segments[2].1 / bar_w - 0.2).abs() < 0.02);
}

#[test]
fn ui_copy_catalog_and_formatters_use_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.panel_title, "播放列表多版本");
    assert_eq!(UI_COPY_CATALOG.active_badge, "当前");
    assert_eq!(UI_COPY_CATALOG.pinned_badge, "已固定");
    assert_eq!(UI_COPY_CATALOG.clone_button, "复制版本");
    assert_eq!(UI_COPY_CATALOG.switch_button, "切换");
    assert_eq!(UI_COPY_CATALOG.promote_button, "提升区间");
    assert_eq!(UI_COPY_CATALOG.diff_added, "新增");
    assert_eq!(UI_COPY_CATALOG.diff_removed, "移除");
    assert_eq!(UI_COPY_CATALOG.diff_modified, "已变更");
    assert_eq!(UI_COPY_CATALOG.empty_hint, "暂无历史版本，可点击复制版本创建备份");

    let entries = ui_copy_entries();
    assert_eq!(entries.len(), 10);
    for entry in entries {
        assert!(is_simplified_chinese_only_copy(entry));
    }

    for extra in [
        COPY_PIN_ACTION,
        COPY_UNPIN_ACTION,
        COPY_CLONED_SUFFIX,
        COPY_NO_DIFF,
        COPY_TOTAL_VERSIONS_LEAD,
        COPY_TOTAL_VERSIONS_TAIL,
        COPY_FOOTER_HINT,
    ] {
        assert!(is_simplified_chinese_only_copy(extra));
    }

    assert_eq!(format_diff_counts_zh(0, 0, 0), COPY_NO_DIFF);
    assert_eq!(format_diff_counts_zh(2, 0, 0), "新增 2");
    assert_eq!(format_diff_counts_zh(3, 1, 4), "新增 3 · 移除 1 · 已变更 4");
    assert_eq!(format_track_meta_zh("主唱轨", 8), "主唱轨 · 共 8 个版本");
}

#[test]
fn state_actions_and_degenerate_bounds_are_safe() {
    let mut state = sample_state(2);
    assert!(state.apply_action(VersionLanesAction::SelectRow(2)));
    assert_eq!(state.selected_version_id, Some(2));
    assert!(state.apply_action(VersionLanesAction::SwitchActive(2)));
    assert_eq!(state.rows.iter().filter(|row| row.is_active).count(), 1);
    assert!(state.rows.iter().any(|row| row.version_id == 2 && row.is_active));
    assert!(state.apply_action(VersionLanesAction::TogglePin(2)));
    assert!(state.rows.iter().any(|row| row.version_id == 2 && row.is_pinned));
    assert!(state.apply_action(VersionLanesAction::PromoteWindow(1)));
    assert_eq!(state.selected_version_id, Some(1));
    assert!(state.apply_action(VersionLanesAction::CloneSelected));
    assert_eq!(state.rows.len(), 3);
    assert_eq!(state.selected_version_id, Some(3));
    assert!(state.rows[2].display_name.ends_with(COPY_CLONED_SUFFIX));
    assert!(!state.apply_action(VersionLanesAction::SelectRow(999)));
    assert!(!state.apply_action(VersionLanesAction::SwitchActive(999)));
    assert!(!state.apply_action(VersionLanesAction::TogglePin(999)));
    assert!(!state.apply_action(VersionLanesAction::PromoteWindow(999)));

    let empty = VersionLanesViewState::new("空");
    assert!(!empty.clone().apply_action(VersionLanesAction::CloneSelected));

    let degenerate_cases = [
        VersionLanesRect::new(0.0, 0.0, 0.0, 0.0),
        VersionLanesRect::new(0.0, 0.0, 80.0, 120.0),
        VersionLanesRect::new(f32::NAN, f32::INFINITY, -30.0, -40.0),
    ];
    for bounds in degenerate_cases {
        let (rects, stats) = build_version_lanes_layout(bounds, &state);
        assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
        assert!(rects.iter().all(VersionLanesRect::is_finite_non_negative));
    }
}
