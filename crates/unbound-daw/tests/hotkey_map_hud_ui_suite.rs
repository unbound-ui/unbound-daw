mod views {
    #[path = "../src/views/hotkey_map_hud_ui/mod.rs"]
    pub mod hotkey_map_hud_ui;
    pub use unbound_daw::views::studio_theme;
}

use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};

use crate::views::hotkey_map_hud_ui::copy::{
    COPY_ACTION_PLAY_PAUSE, COPY_ACTION_SAVE_PROJECT, COPY_ACTION_SPLIT_CLIP, COPY_CONTEXT_ALL,
    COPY_CONFLICT_CRITICAL, COPY_CONFLICT_NONE, COPY_CONFLICT_SUMMARY_ALERT,
    COPY_CONFLICT_SUMMARY_OK, COPY_CONFLICT_WARNING, COPY_EMPTY_BINDINGS, COPY_HUD_TITLE,
    COPY_STATUS_ACTIVE_FILTER, COPY_STATUS_CONFLICT_ONLY, conflict_severity_label,
    format_badge_with_count, format_conflict_lamp_text, format_footer_summary,
    hotkey_context_label,
};
use crate::views::hotkey_map_hud_ui::{
    ConflictSeverity, HOTKEY_MAP_HUD_MAX_PRIMITIVES, HotkeyBinding, HotkeyContext,
    HotkeyMapHudAction, HotkeyMapHudColors, HotkeyMapHudLayout, HotkeyMapHudState,
    HotkeyMapHudView, KEY_HOTKEY_MAP_HUD_CANVAS, KEY_HOTKEY_MAP_HUD_ROOT, MAX_CONTEXT_BADGES,
    MAX_KEYCAPS_PER_BINDING, MAX_VISIBLE_BINDINGS, UI_COPY_CATALOG, apply_hotkey_map_action,
    build_hotkey_map_hud_commands, context_summaries, count_conflicts, highest_conflict,
    visible_bindings,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn make_binding(
    id: u32,
    context: HotkeyContext,
    label: &str,
    keycaps: &[&str],
    conflict: ConflictSeverity,
    note: Option<&str>,
) -> HotkeyBinding {
    HotkeyBinding::new(
        id,
        context,
        label,
        keycaps.iter().map(|cap| String::from(*cap)).collect(),
        conflict,
        note.map(String::from),
    )
}

fn rendered_debug_blob(cmds: &[unbound_ui::widgets::Draw2dCommand]) -> String {
    let mut out = String::new();
    for cmd in cmds {
        out.push_str(&format!("{cmd:?}\n"));
    }
    out
}

#[test]
fn default_state_and_keys_are_valid_and_distinct() {
    let state = HotkeyMapHudState::default();
    assert_eq!(state.theme_id, DawThemeId::Dark);
    assert_eq!(state.active_context, None);
    assert_eq!(state.selected_index, 0);
    assert_eq!(state.hovered_index, None);
    assert!(!state.show_conflicts_only);
    assert_eq!(state.bindings.len(), MAX_VISIBLE_BINDINGS);
    assert_eq!(MAX_CONTEXT_BADGES, HotkeyContext::ALL.len() + 1);
    assert_ne!(KEY_HOTKEY_MAP_HUD_ROOT, 0);
    assert_ne!(KEY_HOTKEY_MAP_HUD_CANVAS, 0);
    assert_ne!(KEY_HOTKEY_MAP_HUD_ROOT, KEY_HOTKEY_MAP_HUD_CANVAS);
}

#[test]
fn all_four_themes_render_distinctly_within_budget() {
    let state = HotkeyMapHudState::default();
    let mut rendered_sets = Vec::with_capacity(DawThemeId::ALL.len());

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
        assert_eq!(
            stats.total_primitives,
            stats.root_primitives
                + stats.header_primitives
                + stats.conflict_lamp_primitives
                + stats.context_badge_primitives
                + stats.binding_row_primitives
                + stats.footer_primitives
        );
        assert!(stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);

        let blob = rendered_debug_blob(&cmds);
        assert!(blob.contains(COPY_HUD_TITLE));
        rendered_sets.push(blob);
    }

    let unique: BTreeSet<String> = rendered_sets.into_iter().collect();
    assert_eq!(unique.len(), DawThemeId::ALL.len());
}

#[test]
fn responsive_viewports_and_tiny_bounds_stay_within_budget() {
    let state = HotkeyMapHudState::default();
    for (w, h) in [
        (120.0_f32, 90.0_f32),
        (360.0, 280.0),
        (640.0, 480.0),
        (1280.0, 720.0),
        (2560.0, 1440.0),
    ] {
        let cmds = build_hotkey_map_hud_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(cmds.len() <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
        assert!(cmds.len() >= 25);
    }
}

#[test]
fn dense_bindings_cap_rows_and_keycaps_within_budget() {
    let mut bindings = Vec::new();
    for idx in 0..18_u32 {
        let context = HotkeyContext::ALL[(idx as usize) % HotkeyContext::ALL.len()];
        let conflict = match idx % 3 {
            0 => ConflictSeverity::Critical,
            1 => ConflictSeverity::Warning,
            _ => ConflictSeverity::None,
        };
        bindings.push(make_binding(
            idx + 1,
            context,
            COPY_ACTION_SPLIT_CLIP,
            &["Ctrl", "Alt", "Shift", "Meta", "K", "Z"],
            conflict,
            Some(COPY_CONFLICT_CRITICAL),
        ));
    }
    let mut state = HotkeyMapHudState::default();
    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetBindings(bindings),
    ));

    let mut cmds = Vec::new();
    let stats = HotkeyMapHudView::render_with_stats(
        &mut cmds,
        Rect::new(0.0, 0.0, 1280.0, 760.0),
        StudioThemeTokens::for_theme(DawThemeId::Light),
        &state,
    );
    assert!(stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
    assert!(stats.keycap_primitives <= MAX_VISIBLE_BINDINGS * MAX_KEYCAPS_PER_BINDING * 2);
    assert_eq!(cmds.len(), stats.total_primitives);
}

#[test]
fn context_filter_and_conflicts_only_narrow_and_reset_cleanly() {
    let mut state = HotkeyMapHudState::default();
    assert_eq!(visible_bindings(&state).len(), 10);

    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetContextFilter(None),
    ));
    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetContextFilter(Some(HotkeyContext::Arrangement)),
    ));
    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetContextFilter(Some(HotkeyContext::Arrangement)),
    ));
    assert_eq!(visible_bindings(&state).len(), 2);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SelectBinding(99),
    ));
    assert_eq!(state.selected_index, 1);
    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::HoverBinding(Some(1)),
    ));
    assert_eq!(state.hovered_index, Some(1));

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::ToggleConflictsOnly,
    ));
    let filtered = visible_bindings(&state);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].conflict, ConflictSeverity::Critical);
    assert_eq!(state.selected_index, 0);
    assert_eq!(state.hovered_index, None);

    let mut cmds = Vec::new();
    let _stats = HotkeyMapHudView::render_with_stats(
        &mut cmds,
        Rect::new(0.0, 0.0, 1080.0, 560.0),
        StudioThemeTokens::for_theme(DawThemeId::Dark),
        &state,
    );
    let blob = rendered_debug_blob(&cmds);
    assert!(blob.contains(COPY_STATUS_ACTIVE_FILTER));
    assert!(blob.contains(COPY_STATUS_CONFLICT_ONLY));

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::ResetFilters,
    ));
    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::ResetFilters,
    ));
    assert_eq!(visible_bindings(&state).len(), 10);
    assert_eq!(state.active_context, None);
    assert!(!state.show_conflicts_only);
}

#[test]
fn actions_update_theme_selection_hover_and_cycle_with_noop_checks() {
    let mut state = HotkeyMapHudState::default();

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));

    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::SelectBinding(0),
    ));
    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::CyclePreviousBinding,
    ));
    assert_eq!(state.selected_index, 9);

    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::CycleNextBinding,
    ));
    assert_eq!(state.selected_index, 0);

    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::HoverBinding(Some(50)),
    ));
    assert!(apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::HoverBinding(Some(3)),
    ));
    assert_eq!(state.hovered_index, Some(3));
    assert!(!apply_hotkey_map_action(
        &mut state,
        HotkeyMapHudAction::HoverBinding(Some(3)),
    ));
}

#[test]
fn conflict_severity_rollup_and_lamp_rendering_for_all_levels() {
    let scenarios = [
        (
            vec![make_binding(
                1,
                HotkeyContext::Global,
                COPY_ACTION_PLAY_PAUSE,
                &["Space"],
                ConflictSeverity::None,
                None,
            )],
            ConflictSeverity::None,
            0usize,
            COPY_CONFLICT_NONE,
            COPY_CONFLICT_SUMMARY_OK,
        ),
        (
            vec![make_binding(
                2,
                HotkeyContext::PianoRoll,
                COPY_ACTION_SAVE_PROJECT,
                &["Ctrl", "D"],
                ConflictSeverity::Warning,
                Some(COPY_CONFLICT_WARNING),
            )],
            ConflictSeverity::Warning,
            1usize,
            COPY_CONFLICT_WARNING,
            "1 项告警",
        ),
        (
            vec![
                make_binding(
                    3,
                    HotkeyContext::PianoRoll,
                    COPY_ACTION_SAVE_PROJECT,
                    &["Ctrl", "D"],
                    ConflictSeverity::Warning,
                    None,
                ),
                make_binding(
                    4,
                    HotkeyContext::Arrangement,
                    COPY_ACTION_SPLIT_CLIP,
                    &["Ctrl", "E"],
                    ConflictSeverity::Critical,
                    Some(COPY_CONFLICT_CRITICAL),
                ),
            ],
            ConflictSeverity::Critical,
            2usize,
            COPY_CONFLICT_CRITICAL,
            "2 项告警",
        ),
    ];

    for (bindings, expected_severity, expected_count, expected_label, expected_fragment) in scenarios
    {
        assert_eq!(highest_conflict(&bindings), expected_severity);
        assert_eq!(count_conflicts(&bindings), expected_count);

        let mut state = HotkeyMapHudState::default();
        assert!(apply_hotkey_map_action(
            &mut state,
            HotkeyMapHudAction::SetBindings(bindings),
        ));

        let mut cmds = Vec::new();
        let stats = HotkeyMapHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 1080.0, 560.0),
            StudioThemeTokens::for_theme(DawThemeId::Dark),
            &state,
        );
        assert!(stats.conflict_lamp_primitives >= 3);
        assert!(stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);

        let blob = rendered_debug_blob(&cmds);
        assert!(blob.contains(expected_label));
        assert!(blob.contains(expected_fragment));
    }
}

#[test]
fn context_summaries_aggregate_counts_symmetrically() {
    let state = HotkeyMapHudState::default();
    let summaries = context_summaries(&state.bindings);
    assert_eq!(summaries.len(), HotkeyContext::ALL.len());
    let total: usize = summaries.iter().map(|s| s.binding_count).sum();
    let conflicts: usize = summaries.iter().map(|s| s.conflict_count).sum();
    assert_eq!(total, state.bindings.len());
    assert_eq!(conflicts, 2);

    let arrangement = summaries
        .iter()
        .find(|s| s.context == HotkeyContext::Arrangement)
        .copied();
    let mixer = summaries
        .iter()
        .find(|s| s.context == HotkeyContext::Mixer)
        .copied();
    assert_eq!(arrangement.map(|s| s.conflict_count), Some(1));
    assert_eq!(mixer.map(|s| s.conflict_count), Some(0));
}

#[test]
fn empty_bindings_and_filter_empty_render_safe_placeholder() {
    let mut empty_state = HotkeyMapHudState::default();
    assert!(apply_hotkey_map_action(
        &mut empty_state,
        HotkeyMapHudAction::SetBindings(Vec::new()),
    ));
    assert!(!apply_hotkey_map_action(
        &mut empty_state,
        HotkeyMapHudAction::SelectBinding(0),
    ));
    assert!(!apply_hotkey_map_action(
        &mut empty_state,
        HotkeyMapHudAction::CycleNextBinding,
    ));
    assert!(!apply_hotkey_map_action(
        &mut empty_state,
        HotkeyMapHudAction::CyclePreviousBinding,
    ));

    let mut empty_cmds = Vec::new();
    let empty_stats = HotkeyMapHudView::render_with_stats(
        &mut empty_cmds,
        Rect::new(0.0, 0.0, 960.0, 520.0),
        StudioThemeTokens::for_theme(DawThemeId::HighContrast),
        &empty_state,
    );
    assert!(empty_stats.conflict_lamp_primitives >= 3);
    assert!(empty_stats.binding_row_primitives >= 3);
    assert_eq!(empty_stats.keycap_primitives, 0);
    assert!(empty_stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
    assert!(rendered_debug_blob(&empty_cmds).contains(COPY_EMPTY_BINDINGS));

    let mut filtered_empty = HotkeyMapHudState::default();
    assert!(apply_hotkey_map_action(
        &mut filtered_empty,
        HotkeyMapHudAction::SetContextFilter(Some(HotkeyContext::Mixer)),
    ));
    assert!(apply_hotkey_map_action(
        &mut filtered_empty,
        HotkeyMapHudAction::ToggleConflictsOnly,
    ));
    assert!(visible_bindings(&filtered_empty).is_empty());

    let mut filtered_cmds = Vec::new();
    let filtered_stats = HotkeyMapHudView::render_with_stats(
        &mut filtered_cmds,
        Rect::new(0.0, 0.0, 960.0, 520.0),
        StudioThemeTokens::for_theme(DawThemeId::Dark),
        &filtered_empty,
    );
    assert_eq!(filtered_stats.keycap_primitives, 0);
    assert!(filtered_stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
    assert!(rendered_debug_blob(&filtered_cmds).contains(COPY_EMPTY_BINDINGS));
}

#[test]
fn colors_mapping_and_layout_invariants_hold() {
    for theme_id in DawThemeId::ALL {
        let colors = HotkeyMapHudColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(
            colors.conflict_accent(ConflictSeverity::None),
            colors.status_success
        );
        assert_eq!(
            colors.conflict_accent(ConflictSeverity::Warning),
            colors.status_warning
        );
        assert_eq!(
            colors.conflict_accent(ConflictSeverity::Critical),
            colors.status_error
        );
        assert_eq!(
            colors.context_accent(HotkeyContext::Global),
            colors.accent_primary
        );
    }

    let layout = HotkeyMapHudLayout::compute(Rect::new(10.0, 20.0, 100.0, 100.0));
    assert!(layout.root_rect.size.x >= 360.0);
    assert!(layout.root_rect.size.y >= 280.0);
    assert!(
        layout.header_rect.origin.y + layout.header_rect.size.y
            <= layout.context_strip_rect.origin.y
    );
    assert!(
        layout.context_strip_rect.origin.y + layout.context_strip_rect.size.y
            <= layout.bindings_rect.origin.y
    );
    assert!(
        layout.bindings_rect.origin.y + layout.bindings_rect.size.y
            <= layout.footer_rect.origin.y
    );
}

#[test]
fn copy_catalog_and_formatters_are_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 38);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(entry.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
    }

    for ctx in HotkeyContext::ALL {
        let label = hotkey_context_label(ctx);
        assert!(UI_COPY_CATALOG.contains(&label));
    }
    for severity in [
        ConflictSeverity::None,
        ConflictSeverity::Warning,
        ConflictSeverity::Critical,
    ] {
        let label = conflict_severity_label(severity);
        assert!(UI_COPY_CATALOG.contains(&label));
    }

    assert_eq!(
        format_badge_with_count(COPY_CONTEXT_ALL, 10),
        "全部上下文 (10)"
    );
    assert_eq!(
        format_conflict_lamp_text(ConflictSeverity::None, 0),
        format!("{COPY_CONFLICT_NONE} · {COPY_CONFLICT_SUMMARY_OK}")
    );
    assert_eq!(
        format_conflict_lamp_text(ConflictSeverity::Critical, 2),
        format!("{COPY_CONFLICT_CRITICAL} · 2 项告警")
    );
    assert_eq!(
        format_footer_summary(4, 10, 2),
        "显示 4/10 项 · 冲突 2 项"
    );
    assert!(UI_COPY_CATALOG.contains(&COPY_CONFLICT_SUMMARY_ALERT));
}
