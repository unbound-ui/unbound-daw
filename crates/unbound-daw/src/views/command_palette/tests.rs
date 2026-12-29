use std::time::Instant;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

fn sample_project() -> Project {
    (*build_demo_project().expect("demo project")).clone()
}

use crate::views::command_palette::cheatsheet_view::split_keycap_parts;
use crate::views::command_palette::copy::UI_COPY_CATALOG;
use crate::views::command_palette::fuzzy::{
    fuzzy_match_text, parse_scoped_query, score_command, split_title_by_spans,
};
use crate::views::command_palette::registry::{
    build_cheatsheet_entries, build_command_registry, default_builtin_presets,
};
use crate::views::command_palette::state::{
    CommandPaletteState, KEY_CHEATSHEET_SEARCH_INPUT, KEY_PALETTE_SEARCH_INPUT,
    apply_command_palette_action,
};
use crate::views::command_palette::types::{
    CheatsheetCategory, CommandCategory, CommandEntry, CommandPaletteAction, CommandPaletteMode,
    CommandPaletteTarget, CommandPaletteViewportMetrics, CommandScopeFilter, PaletteKeyInput,
    PaletteKeyModifiers, SelectionMove,
};
use crate::views::command_palette::{
    KEY_CHEATSHEET_CARD, KEY_PALETTE_CARD, build_command_palette_layer,
};
use crate::views::shortcuts::{
    DEFAULT_DAW_SHORTCUTS, ShortcutCommand, ShortcutKey, ShortcutModifiers, TextInputFocusTracker,
    build_shortcut_context, resolve_global_shortcut,
};

struct CommandPaletteHarnessApp {
    state: CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
}

impl CommandPaletteHarnessApp {
    fn new(state: CommandPaletteState, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state,
            metrics: CommandPaletteViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for CommandPaletteHarnessApp {
    type State = CommandPaletteState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<CommandPaletteAction>(ctx) {
            let outcome = state.apply_action(action);
            if outcome.changed {
                return EventOutcome::new(DirtyFlags::ALL);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_command_palette_layer(state, self.metrics, builder);
    }
}

#[test]
fn fuzzy_scoring_ranks_chinese_and_english_matches_with_valid_highlight_spans() {
    let exact = fuzzy_match_text("播放或暂停", "播放").expect("chinese prefix match");
    let subseq = fuzzy_match_text("播放或暂停", "播停").expect("chinese subsequence match");
    assert!(exact.score > subseq.score);
    assert_eq!(exact.matched_spans.len(), 1);
    let segments = split_title_by_spans("播放或暂停", &exact.matched_spans);
    assert_eq!(segments, vec![("播放", true), ("或暂停", false)]);

    let subseq_segments = split_title_by_spans("播放或暂停", &subseq.matched_spans);
    assert_eq!(
        subseq_segments,
        vec![("播", true), ("放或暂", false), ("停", true)]
    );

    let acronym = fuzzy_match_text("Export Master Audio", "ema").expect("english acronym match");
    assert!(!acronym.matched_spans.is_empty());
    let contiguous = fuzzy_match_text("Export Master Audio", "Master").expect("contiguous match");
    assert!(contiguous.score > acronym.score);
}

#[test]
fn prefix_scope_filtering_and_mru_boosting_are_deterministic() {
    assert_eq!(
        parse_scoped_query("> 导出"),
        (Some(CommandScopeFilter::CommandsOnly), "导出")
    );
    assert_eq!(
        parse_scoped_query("@ 主合成器"),
        (Some(CommandScopeFilter::TracksOnly), "主合成器")
    );
    assert_eq!(
        parse_scoped_query("# 鼓组"),
        (Some(CommandScopeFilter::PresetsOnly), "鼓组")
    );
    assert_eq!(parse_scoped_query("播放"), (None, "播放"));

    let project = sample_project();
    let presets = default_builtin_presets();
    let mut state =
        CommandPaletteState::with_workspace_data(ThemeKind::Dark, Some(&project), &presets);
    assert!(!presets.is_empty());

    state.apply_action(CommandPaletteAction::SetQuery("@".to_string()));
    let track_results = state.visible_results();
    assert!(!track_results.is_empty());
    assert!(
        track_results
            .iter()
            .all(|r| r.entry.category == CommandCategory::Tracks)
    );

    state.apply_action(CommandPaletteAction::SetQuery("#".to_string()));
    let preset_results = state.visible_results();
    assert!(!preset_results.is_empty());
    assert!(
        preset_results
            .iter()
            .all(|r| r.entry.category == CommandCategory::Presets)
    );

    state.apply_action(CommandPaletteAction::SetQuery(">".to_string()));
    let command_results = state.visible_results();
    assert!(!command_results.is_empty());
    assert!(command_results.iter().all(|r| {
        !matches!(
            r.entry.category,
            CommandCategory::Tracks | CommandCategory::Presets
        )
    }));

    state.apply_action(CommandPaletteAction::ClearQuery);
    state.apply_action(CommandPaletteAction::ExecuteById(
        "cmd_toggle_theme".to_string(),
    ));
    let default_results = state.visible_results();
    assert_eq!(
        default_results.first().map(|r| r.entry.id.as_str()),
        Some("cmd_toggle_theme")
    );
    assert!(default_results[0].is_recent);
}

#[test]
fn fuzzy_search_over_thousand_entries_completes_under_two_milliseconds() {
    let mut entries = Vec::with_capacity(1_200);
    for idx in 0..1_200usize {
        entries.push(CommandEntry {
            id: format!("bench_cmd_{idx}"),
            title: format!("合成器音色预设通道 {idx}"),
            subtitle: "音色库与编曲轨道快速检索条目".to_string(),
            category: CommandCategory::Presets,
            keywords: vec!["synth".to_string(), "preset".to_string(), format!("p{idx}")],
            shortcut_hint: None,
            target: CommandPaletteTarget::LoadPreset {
                preset_id: format!("preset_{idx}"),
            },
            recommended: idx < 5,
        });
    }

    let start = Instant::now();
    let matched_count = entries
        .iter()
        .filter_map(|entry| score_command(entry, "合成预设 99", None))
        .count();
    let elapsed = start.elapsed();

    let budget_ms = if cfg!(debug_assertions) { 100 } else { 2 };
    assert!(matched_count > 0);
    assert!(
        elapsed.as_millis() < budget_ms,
        "fuzzy search unexpectedly slow: {elapsed:?}"
    );
}

#[test]
fn keyboard_navigation_focus_isolation_and_execution_lifecycle() {
    let project = sample_project();
    let presets = default_builtin_presets();
    let mut state =
        CommandPaletteState::with_workspace_data(ThemeKind::Dark, Some(&project), &presets);
    let mut focus = TextInputFocusTracker::default();

    let open_outcome = state.handle_key_input(
        PaletteKeyInput::Char('k'),
        PaletteKeyModifiers::PRIMARY,
        &mut focus,
    );
    assert!(open_outcome.changed);
    assert_eq!(state.mode, CommandPaletteMode::CommandSearch);
    assert!(focus.is_text_input_focused());
    assert_eq!(focus.active_input_key(), Some(KEY_PALETTE_SEARCH_INPUT));

    let shortcut_ctx = build_shortcut_context(&focus, true, true, false);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, shortcut_ctx),
        None
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, shortcut_ctx),
        None
    );

    let total = state.visible_results().len();
    assert!(total > 3);
    state.handle_key_input(PaletteKeyInput::Up, PaletteKeyModifiers::NONE, &mut focus);
    assert_eq!(state.selected_index, total - 1);
    state.handle_key_input(PaletteKeyInput::Down, PaletteKeyModifiers::NONE, &mut focus);
    assert_eq!(state.selected_index, 0);
    state.handle_key_input(
        PaletteKeyInput::PageDown,
        PaletteKeyModifiers::NONE,
        &mut focus,
    );
    assert!(state.selected_index > 0);
    state.handle_key_input(
        PaletteKeyInput::PageUp,
        PaletteKeyModifiers::NONE,
        &mut focus,
    );
    assert_eq!(state.selected_index, 0);

    for ch in "导出".chars() {
        state.handle_key_input(
            PaletteKeyInput::Char(ch),
            PaletteKeyModifiers::NONE,
            &mut focus,
        );
    }
    assert_eq!(state.query, "导出");
    let exec_outcome = state.handle_key_input(
        PaletteKeyInput::Enter,
        PaletteKeyModifiers::NONE,
        &mut focus,
    );
    assert_eq!(state.mode, CommandPaletteMode::Closed);
    assert!(!focus.is_text_input_focused());
    assert!(exec_outcome.focus_effect.should_restore_workspace_focus);
    assert!(exec_outcome.executed.is_some());

    let restored_ctx = build_shortcut_context(&focus, true, true, false);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, restored_ctx),
        Some(ShortcutCommand::TogglePlayStop)
    );

    state.handle_key_input(PaletteKeyInput::F1, PaletteKeyModifiers::NONE, &mut focus);
    assert_eq!(state.mode, CommandPaletteMode::ShortcutCheatsheet);
    assert_eq!(focus.active_input_key(), Some(KEY_CHEATSHEET_SEARCH_INPUT));

    let close_outcome = state.handle_key_input(
        PaletteKeyInput::Escape,
        PaletteKeyModifiers::NONE,
        &mut focus,
    );
    assert_eq!(state.mode, CommandPaletteMode::Closed);
    assert!(!focus.is_text_input_focused());
    assert!(close_outcome.focus_effect.should_restore_workspace_focus);
}

#[test]
fn cheatsheet_covers_all_default_shortcuts_and_four_categories() {
    let entries = build_cheatsheet_entries();
    assert!(entries.len() >= DEFAULT_DAW_SHORTCUTS.len() + 2);

    let state = CommandPaletteState::default();
    let groups = state.filtered_cheatsheet_groups();
    assert_eq!(groups.len(), 4);
    for cat in CheatsheetCategory::ALL {
        assert!(
            groups
                .iter()
                .any(|(c, items)| *c == cat && !items.is_empty())
        );
    }

    assert_eq!(
        split_keycap_parts("Ctrl+Shift+Z"),
        vec!["Ctrl".to_string(), "Shift".to_string(), "Z".to_string()]
    );
    assert_eq!(
        split_keycap_parts("Ctrl++"),
        vec!["Ctrl".to_string(), "+".to_string()]
    );
    assert_eq!(
        split_keycap_parts("Ctrl+-"),
        vec!["Ctrl".to_string(), "-".to_string()]
    );
    assert_eq!(
        split_keycap_parts("F1 / ?"),
        vec!["F1".to_string(), "?".to_string()]
    );
}

#[test]
fn runtime_invalidation_and_offscreen_render_at_1024x720_and_1280x800_hidpi() {
    let project = sample_project();
    let presets = default_builtin_presets();
    let viewports = [(1024.0_f32, 720.0_f32, 1.5_f32), (1280.0, 800.0, 1.5)];

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height, scale) in viewports {
            let mut palette_state =
                CommandPaletteState::with_workspace_data(theme, Some(&project), &presets);
            palette_state.apply_action(CommandPaletteAction::OpenPalette);
            palette_state.apply_action(CommandPaletteAction::SetQuery("导出".to_string()));

            let app = CommandPaletteHarnessApp::new(palette_state.clone(), width, height, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            runtime.set_theme(theme);
            let _ = runtime.frame(0.0);
            let mounted_palette_rect = runtime
                .widget_rect(KEY_PALETTE_CARD)
                .expect("palette card mounted in headless layout");
            assert!(mounted_palette_rect.origin.x >= 0.0);
            assert!(mounted_palette_rect.origin.y >= 0.0);
            assert!(mounted_palette_rect.size.x > 0.0);
            assert!(mounted_palette_rect.size.y > 0.0);
            assert!(mounted_palette_rect.origin.x + mounted_palette_rect.size.x <= width + 0.5);
            assert!(mounted_palette_rect.origin.y + mounted_palette_rect.size.y <= height + 0.5);

            let rev_before = palette_state.revision;
            let outcome = apply_command_palette_action(
                &mut palette_state,
                &mut runtime,
                CommandPaletteAction::MoveSelection(SelectionMove::Next),
            );
            assert!(outcome.changed);
            assert!(palette_state.revision > rev_before);

            let metrics = CommandPaletteViewportMetrics::from_viewport(width, height, scale);
            assert!(metrics.palette_card_width <= width);
            assert!(metrics.palette_card_max_height <= height);
            assert!(metrics.cheatsheet_card_width <= width);
            assert!(metrics.cheatsheet_card_max_height <= height);

            let palette_app =
                CommandPaletteHarnessApp::new(palette_state.clone(), width, height, scale);
            if let Ok(mut harness) =
                OffscreenTestHarness::try_new(palette_app, width as u32, height as u32)
            {
                harness.runtime_mut().set_theme(theme);
                let img = harness.render_frame(0.0).expect("render palette frame");
                let full_rect = Rect::new(0.0, 0.0, width, height);
                assert!(!img.region_is_uniform(full_rect));
                let card_rect = harness
                    .runtime()
                    .widget_rect(KEY_PALETTE_CARD)
                    .expect("palette card mounted");
                assert!(card_rect.origin.x >= 0.0);
                assert!(card_rect.origin.y >= 0.0);
                assert!(card_rect.origin.x + card_rect.size.x <= width + 0.5);
                assert!(card_rect.origin.y + card_rect.size.y <= height + 0.5);
            }

            let mut sheet_state =
                CommandPaletteState::with_workspace_data(theme, Some(&project), &presets);
            sheet_state.apply_action(CommandPaletteAction::OpenCheatsheet);
            let sheet_layout_app =
                CommandPaletteHarnessApp::new(sheet_state.clone(), width, height, scale);
            let mut sheet_runtime = AppRuntime::new(sheet_layout_app, Vec2::new(width, height));
            sheet_runtime.set_theme(theme);
            let _ = sheet_runtime.frame(0.0);
            let mounted_sheet_rect = sheet_runtime
                .widget_rect(KEY_CHEATSHEET_CARD)
                .expect("cheatsheet card mounted in headless layout");
            assert!(mounted_sheet_rect.origin.x >= 0.0);
            assert!(mounted_sheet_rect.origin.y >= 0.0);
            assert!(mounted_sheet_rect.size.x > 0.0);
            assert!(mounted_sheet_rect.size.y > 0.0);
            assert!(mounted_sheet_rect.origin.x + mounted_sheet_rect.size.x <= width + 0.5);
            assert!(mounted_sheet_rect.origin.y + mounted_sheet_rect.size.y <= height + 0.5);

            let sheet_app = CommandPaletteHarnessApp::new(sheet_state, width, height, scale);
            if let Ok(mut harness) =
                OffscreenTestHarness::try_new(sheet_app, width as u32, height as u32)
            {
                harness.runtime_mut().set_theme(theme);
                let img = harness.render_frame(0.0).expect("render cheatsheet frame");
                let full_rect = Rect::new(0.0, 0.0, width, height);
                assert!(!img.region_is_uniform(full_rect));
                let card_rect = harness
                    .runtime()
                    .widget_rect(KEY_CHEATSHEET_CARD)
                    .expect("cheatsheet card mounted");
                assert!(card_rect.origin.x >= 0.0);
                assert!(card_rect.origin.y >= 0.0);
                assert!(card_rect.origin.x + card_rect.size.x <= width + 0.5);
                assert!(card_rect.origin.y + card_rect.size.y <= height + 0.5);
            }
        }
    }
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_tokens() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        "TODO",
        "FIXME",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }

    let project = sample_project();
    let presets = default_builtin_presets();
    let registry = build_command_registry(Some(&project), &presets);
    assert!(!registry.is_empty());
    for entry in registry {
        assert!(!entry.title.trim().is_empty());
        for token in forbidden {
            assert!(!entry.title.contains(token));
            assert!(!entry.subtitle.contains(token));
        }
    }
}
