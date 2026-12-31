use unbound_ui::math::{Rect, Vec2};

use crate::views::live_setlist_console_ui::copy::UI_COPY_CATALOG;
use crate::views::live_setlist_console_ui::draw::{
    PRIMITIVE_BUDGET_CAP, render_live_setlist_console,
};
use crate::views::live_setlist_console_ui::layout::{compute_layout, hit_test};
use crate::views::live_setlist_console_ui::state::{
    LiveSetlistConsoleAction, LiveSetlistConsoleState, MAX_VISIBLE_SONG_ROWS, SetlistFilter,
    sample_50_songs_state,
};
use crate::views::live_setlist_console_ui::theme::LiveSetlistConsolePalette;
use crate::views::studio_theme::ssot::DawThemeId;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
}

#[test]
fn primitive_budget_holds_across_all_four_themes_with_50_songs() {
    let state = sample_50_songs_state();
    let bounds = Rect::new(0.0, 0.0, 1440.0, 900.0);
    for theme_id in DawThemeId::ALL {
        let (cmds, metrics, _layout) = render_live_setlist_console(&state, bounds, theme_id);
        assert!(metrics.within_budget);
        assert!(cmds.len() <= PRIMITIVE_BUDGET_CAP);
        assert_eq!(cmds.len(), metrics.total_primitives);
        assert!(metrics.rendered_song_rows <= MAX_VISIBLE_SONG_ROWS);
        assert_eq!(metrics.rendered_song_rows, MAX_VISIBLE_SONG_ROWS);
    }
}

#[test]
fn primitive_budget_holds_on_compact_and_4k_viewports() {
    let state = sample_50_songs_state();
    let viewports = [
        Rect::new(0.0, 0.0, 960.0, 600.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
        Rect::new(0.0, 0.0, 3840.0, 2160.0),
    ];
    for bounds in viewports {
        let (_cmds, metrics, _layout) =
            render_live_setlist_console(&state, bounds, DawThemeId::HighContrast);
        assert!(metrics.within_budget);
        assert!(metrics.total_primitives <= PRIMITIVE_BUDGET_CAP);
        assert!(metrics.rendered_song_rows <= MAX_VISIBLE_SONG_ROWS);
    }
}

#[test]
fn virtualized_window_clamps_scroll_offset_for_50_songs() {
    let mut state = sample_50_songs_state();
    assert_eq!(state.songs.len(), 50);
    state.set_scroll_offset(999);
    let (visible, start, end, total) = state.visible_song_window();
    assert_eq!(total, 50);
    assert_eq!(visible.len(), MAX_VISIBLE_SONG_ROWS);
    assert_eq!(start, 50 - MAX_VISIBLE_SONG_ROWS);
    assert_eq!(end, 50);
}

#[test]
fn hit_test_maps_controls_filters_rows_and_cues_to_actions() {
    let state = sample_50_songs_state();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = compute_layout(&state, bounds);

    assert_eq!(
        hit_test(&layout, center_of(layout.lock_badge_button)),
        Some(LiveSetlistConsoleAction::ToggleShowLock)
    );
    assert_eq!(
        hit_test(&layout, center_of(layout.arm_next_button)),
        Some(LiveSetlistConsoleAction::ArmNext)
    );
    assert_eq!(
        hit_test(&layout, center_of(layout.switch_now_button)),
        Some(LiveSetlistConsoleAction::TriggerSwitchNow)
    );
    if let Some(tab) = layout.filter_tabs.get(1) {
        assert_eq!(
            hit_test(&layout, center_of(tab.rect)),
            Some(LiveSetlistConsoleAction::SelectFilter(tab.filter))
        );
    }
    if let Some(row) = layout.song_rows.get(2) {
        assert_eq!(
            hit_test(&layout, center_of(row.rect)),
            Some(LiveSetlistConsoleAction::ArmSong(row.song_index))
        );
    }
    if let Some(chip) = layout.cue_chips.get(1) {
        assert_eq!(
            hit_test(&layout, center_of(chip.rect)),
            Some(LiveSetlistConsoleAction::JumpCue(chip.cue_id.clone()))
        );
    }
}

#[test]
fn show_lock_blocks_arm_switch_and_cue_jump() {
    let mut state = sample_50_songs_state();
    assert!(state.apply_action(LiveSetlistConsoleAction::ToggleShowLock));
    assert!(state.show_locked);
    assert!(!state.apply_action(LiveSetlistConsoleAction::ArmSong(5)));
    assert!(!state.apply_action(LiveSetlistConsoleAction::ArmNext));
    assert!(!state.apply_action(LiveSetlistConsoleAction::TriggerSwitchNow));
    assert!(!state.apply_action(LiveSetlistConsoleAction::JumpCue("s00_c2".to_string())));
    assert_eq!(state.active_song_index, 0);
    assert_eq!(state.armed_song_index, Some(1));
    assert!(state.apply_action(LiveSetlistConsoleAction::ToggleShowLock));
    assert!(!state.show_locked);
}

#[test]
fn arm_and_switch_now_advance_active_song_and_preload_next() {
    let mut state = sample_50_songs_state();
    assert!(state.apply_action(LiveSetlistConsoleAction::ArmSong(4)));
    assert_eq!(state.armed_song_index, Some(4));
    assert!(state.apply_action(LiveSetlistConsoleAction::TriggerSwitchNow));
    assert_eq!(state.active_song_index, 4);
    assert_eq!(state.armed_song_index, Some(5));
    assert_eq!(state.active_cue_index, 0);
}

#[test]
fn arm_next_wraps_around_setlist_end() {
    let mut state = sample_50_songs_state();
    let last = state.songs.len() - 1;
    assert!(state.apply_action(LiveSetlistConsoleAction::ArmSong(last)));
    assert!(state.apply_action(LiveSetlistConsoleAction::ArmNext));
    assert_eq!(state.armed_song_index, Some(0));
}

#[test]
fn select_filter_updates_visible_subset() {
    let mut state = sample_50_songs_state();
    assert!(state.apply_action(LiveSetlistConsoleAction::SelectFilter(
        SetlistFilter::ArmedOnly
    )));
    let (visible, _start, _end, total) = state.visible_song_window();
    assert_eq!(total, 1);
    assert_eq!(visible, vec![1]);
    assert!(state.apply_action(LiveSetlistConsoleAction::SelectFilter(
        SetlistFilter::ReadyOnly
    )));
    let (_ready_visible, _s, _e, ready_total) = state.visible_song_window();
    assert!(ready_total > 0 && ready_total < 50);
}

#[test]
fn jump_cue_updates_active_cue_and_resets_progress() {
    let mut state = sample_50_songs_state();
    state.cue_progress = 0.85;
    assert!(state.apply_action(LiveSetlistConsoleAction::JumpCue("s00_c3".to_string())));
    assert_eq!(state.active_cue_index, 3);
    assert_eq!(state.cue_progress, 0.0);
    assert!(!state.apply_action(LiveSetlistConsoleAction::JumpCue("missing_cue".to_string())));
}

#[test]
fn copy_catalog_contains_only_non_empty_simplified_chinese_entries() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn palette_resolves_all_four_daw_themes_without_direct_rgba() {
    for theme_id in DawThemeId::ALL {
        let palette = LiveSetlistConsolePalette::for_theme(theme_id);
        assert_eq!(palette.theme_id, theme_id);
        assert_eq!(palette.is_high_contrast(), theme_id.is_high_contrast());
    }
    let empty_state = LiveSetlistConsoleState::default();
    let (_cmds, metrics, _layout) = render_live_setlist_console(
        &empty_state,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        DawThemeId::WarmAnalog,
    );
    assert!(metrics.within_budget);
    assert_eq!(metrics.rendered_song_rows, 0);
}

#[test]
fn source_files_have_no_forbidden_rgba_literal() {
    let needle = concat!("Draw2dColor", "::", "Rgba");
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("theme.rs"),
        include_str!("state.rs"),
        include_str!("layout.rs"),
        include_str!("draw.rs"),
    ];
    for src in sources {
        assert!(!src.contains(needle));
    }
}
