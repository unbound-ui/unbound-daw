use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::*;

#[test]
fn all_four_themes_render_distinctly_within_budget() {
    let state = HotkeyMapHudState::default();
    let mut baseline_cmds = None;
    let mut distinct_count = 0usize;

    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let stats = HotkeyMapHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 1080.0, 560.0),
            StudioThemeTokens::for_theme(theme_id),
            &state,
        );
        assert!(stats.root_primitives >= 1);
        assert!(stats.header_primitives >= 3);
        assert!(stats.conflict_lamp_primitives >= 3);
        assert!(stats.context_badge_primitives >= 12);
        assert!(stats.binding_row_primitives >= 20);
        assert!(stats.keycap_primitives >= 10);
        assert!(stats.footer_primitives >= 3);
        assert!(stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);

        if let Some(prev) = &baseline_cmds {
            if prev != &cmds {
                distinct_count += 1;
            }
        } else {
            baseline_cmds = Some(cmds);
        }
    }

    assert_eq!(distinct_count, 3);
}

#[test]
fn responsive_viewports_stay_within_budget() {
    let state = HotkeyMapHudState::default();
    for (w, h) in [(640.0_f32, 480.0_f32), (1280.0, 720.0), (2560.0, 1440.0)] {
        let cmds = build_hotkey_map_hud_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(cmds.len() <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
        assert!(cmds.len() > 50);
    }
}

#[test]
fn context_filter_and_conflicts_only_narrow_visible_bindings() {
    let mut state = HotkeyMapHudState::default();
    assert_eq!(visible_bindings(&state).len(), 10);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetContextFilter(Some(HotkeyContext::Arrangement)),
    ));
    assert_eq!(visible_bindings(&state).len(), 2);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::ToggleConflictsOnly,
    ));
    let filtered = visible_bindings(&state);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].conflict, ConflictSeverity::Critical);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::ResetFilters,
    ));
    assert_eq!(visible_bindings(&state).len(), 10);
}

#[test]
fn actions_update_selection_theme_hover_and_cycle() {
    let mut state = HotkeyMapHudState::default();
    assert_eq!(state.selected_index, 0);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SelectBinding(2),
    ));
    assert_eq!(state.selected_index, 2);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::CycleNextBinding,
    ));
    assert_eq!(state.selected_index, 3);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::CyclePreviousBinding,
    ));
    assert_eq!(state.selected_index, 2);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::HoverBinding(Some(4)),
    ));
    assert_eq!(state.hovered_index, Some(4));

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::ResetFilters,
    ));
    assert_eq!(state.selected_index, 0);
    assert_eq!(state.hovered_index, None);
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(entry.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
    }
}

#[test]
fn empty_bindings_renders_safe_placeholder() {
    let mut state = HotkeyMapHudState::default();
    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetBindings(Vec::new()),
    ));
    let mut cmds = Vec::new();
    let stats = HotkeyMapHudView::render_with_stats(
        &mut cmds,
        Rect::new(0.0, 0.0, 960.0, 520.0),
        StudioThemeTokens::for_theme(DawThemeId::HighContrast),
        &state,
    );
    assert!(stats.conflict_lamp_primitives >= 3);
    assert!(stats.binding_row_primitives >= 3);
    assert_eq!(stats.keycap_primitives, 0);
    assert!(stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
}

#[test]
fn conflict_severity_rollup_detects_critical_warning_and_none() {
    let state = HotkeyMapHudState::default();
    assert_eq!(highest_conflict(&state.bindings), ConflictSeverity::Critical);
    assert_eq!(count_conflicts(&state.bindings), 2);

    let clean = vec![HotkeyBinding::new(
        1,
        HotkeyContext::Global,
        COPY_ACTION_PLAY_PAUSE,
        vec![String::from("Space")],
        ConflictSeverity::None,
        None,
    )];
    assert_eq!(highest_conflict(&clean), ConflictSeverity::None);
    assert_eq!(count_conflicts(&clean), 0);
}

#[test]
fn context_summaries_aggregate_counts_without_hash_collections() {
    let state = HotkeyMapHudState::default();
    let summaries = context_summaries(&state.bindings);
    assert_eq!(summaries.len(), HotkeyContext::ALL.len());
    let total: usize = summaries.iter().map(|s| s.binding_count).sum();
    let conflicts: usize = summaries.iter().map(|s| s.conflict_count).sum();
    assert_eq!(total, state.bindings.len());
    assert_eq!(conflicts, 2);
}
