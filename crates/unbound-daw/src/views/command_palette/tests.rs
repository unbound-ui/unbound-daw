use std::time::Instant;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preset_library::PresetCatalog;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::command_palette::cheatsheet_view::build_shortcuts_cheatsheet_overlay;
use crate::views::command_palette::copy::UI_COPY_CATALOG;
use crate::views::command_palette::fuzzy::{
    merge_spans, parse_prefix, score_entry, split_title_segments,
};
use crate::views::command_palette::palette_view::build_command_palette_overlay;
use crate::views::command_palette::registry::{
    CommandRegistry, build_cheatsheet_items, split_key_caps,
};
use crate::views::command_palette::state::CommandPaletteState;
use crate::views::command_palette::types::{
    CommandCategory, CommandEntry, CommandKeyInput, CommandPaletteAction, CommandPaletteOutcome,
    CommandPaletteTarget, CommandPaletteViewportMetrics, HighlightSpan, KEY_CHEATSHEET_DIALOG,
    KEY_CHEATSHEET_OVERLAY, KEY_PALETTE_DIALOG, KEY_PALETTE_OVERLAY, KEY_PALETTE_RESULTS_LIST,
    KEY_PALETTE_RESULTS_SCROLL, SearchPrefix, ShortcutCategory,
};
use crate::views::shortcuts::{TextInputFieldKind, TextInputFocusTracker};

struct PaletteTestApp {
    initial: CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    cheatsheet_mode: bool,
}

impl PaletteTestApp {
    fn new(
        state: CommandPaletteState,
        width: f32,
        height: f32,
        scale: f32,
        cheatsheet_mode: bool,
    ) -> Self {
        Self {
            initial: state,
            metrics: CommandPaletteViewportMetrics::from_viewport(width, height, scale),
            cheatsheet_mode,
        }
    }
}

impl Application for PaletteTestApp {
    type State = CommandPaletteState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        let mut focus = TextInputFocusTracker::default();
        if let Some(action) = event.action::<CommandPaletteAction>(ctx) {
            let outcome = state.apply_action(action, &mut focus);
            if !matches!(outcome, CommandPaletteOutcome::None) {
                return EventOutcome::new(DirtyFlags::ALL);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        if self.cheatsheet_mode {
            build_shortcuts_cheatsheet_overlay(state, self.metrics, builder);
        } else {
            build_command_palette_overlay(state, self.metrics, builder);
        }
    }
}

#[test]
fn prefix_parsing_covers_all_modes() {
    assert_eq!(parse_prefix("导出"), (SearchPrefix::All, "导出"));
    assert_eq!(parse_prefix("> 播放"), (SearchPrefix::CommandOnly, "播放"));
    assert_eq!(parse_prefix("@主旋律"), (SearchPrefix::TrackOnly, "主旋律"));
    assert_eq!(parse_prefix("#温暖"), (SearchPrefix::PresetOnly, "温暖"));
    assert_eq!(parse_prefix("  >   "), (SearchPrefix::CommandOnly, ""));
}

#[test]
fn fuzzy_scorer_prefers_prefix_and_exact_over_subsequence_and_produces_utf8_spans() {
    let (exact_score, exact_spans) = score_entry(
        "导出 WAV 音频",
        "导出 wav 音频",
        "",
        "",
        "导出 wav 音频",
        false,
        None,
    )
    .expect("exact match");
    let (prefix_score, prefix_spans) = score_entry(
        "导出 WAV 音频",
        "导出 wav 音频",
        "",
        "",
        "导出",
        false,
        None,
    )
    .expect("prefix match");
    let (sub_score, sub_spans) = score_entry(
        "导出 WAV 音频",
        "导出 wav 音频",
        "",
        "",
        "导音",
        false,
        None,
    )
    .expect("subsequence match");
    let (acronym_score, acronym_spans) = score_entry(
        "Open Project File",
        "open project file",
        "",
        "",
        "opf",
        false,
        None,
    )
    .expect("acronym match");

    assert!(exact_score > prefix_score);
    assert!(prefix_score > sub_score);
    assert!(!exact_spans.is_empty());
    assert!(!prefix_spans.is_empty());
    assert!(!sub_spans.is_empty());
    assert!(acronym_score > 0);
    assert_eq!(acronym_spans.len(), 3);

    let segs = split_title_segments("导出 WAV 音频", &prefix_spans);
    assert!(segs.iter().any(|(txt, hit)| *hit && *txt == "导出"));
    assert!(segs.iter().any(|(_, hit)| !*hit));
}

#[test]
fn merge_spans_combines_overlapping_ranges_safely() {
    let merged = merge_spans(
        vec![
            HighlightSpan {
                start_byte: 0,
                end_byte: 4,
            },
            HighlightSpan {
                start_byte: 2,
                end_byte: 6,
            },
            HighlightSpan {
                start_byte: 8,
                end_byte: 10,
            },
        ],
        12,
    );
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].start_byte, 0);
    assert_eq!(merged[0].end_byte, 6);
    assert_eq!(merged[1].start_byte, 8);
    assert_eq!(merged[1].end_byte, 10);
}

#[test]
fn empty_query_shows_mru_before_recommended_and_prefix_filters_registry() {
    let project = Project::new(
        NonEmptyString::new("测试工程").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
        ),
    );
    let catalog = PresetCatalog::with_builtins().ok();
    let mut state =
        CommandPaletteState::from_sources(ThemeKind::Dark, Some(&project), catalog.as_ref());
    let mut focus = TextInputFocusTracker::default();

    state.open(&mut focus);
    assert!(!state.cached_matches.is_empty());
    assert!(state.cached_matches.iter().all(|m| {
        state
            .registry
            .get(m.entry_index)
            .is_some_and(|e| e.recommended)
    }));

    state.record_mru("cmd.edit.redo");
    state.refresh_matches();
    let first = state
        .registry
        .get(state.cached_matches[0].entry_index)
        .expect("first entry");
    assert_eq!(first.id, "cmd.edit.redo");
    assert!(state.cached_matches[0].matched_via_mru);

    state.set_query(">");
    assert!(state.cached_matches.iter().all(|m| {
        state.registry.get(m.entry_index).is_some_and(|e| {
            matches!(
                e.category,
                CommandCategory::Command | CommandCategory::Shortcut
            )
        })
    }));

    if catalog.as_ref().is_some_and(|c| !c.is_empty()) {
        state.set_query("#");
        assert!(state.cached_matches.iter().all(|m| {
            state
                .registry
                .get(m.entry_index)
                .is_some_and(|e| e.category == CommandCategory::Preset)
        }));
    }
}

#[test]
fn keyboard_navigation_wraps_pages_executes_and_restores_focus() {
    let mut state = CommandPaletteState::default();
    let mut focus = TextInputFocusTracker::default();
    focus.focus(9999, TextInputFieldKind::ProjectTitle);

    state.open(&mut focus);
    assert!(state.is_open);
    assert!(focus.is_text_input_focused());
    assert_eq!(state.previous_focus_key, Some(9999));

    let count = state.cached_matches.len();
    assert!(count >= 3);

    state.handle_key(CommandKeyInput::ArrowUp, &mut focus);
    assert_eq!(state.selected_index, count - 1);

    state.handle_key(CommandKeyInput::ArrowDown, &mut focus);
    assert_eq!(state.selected_index, 0);

    state.handle_key(CommandKeyInput::PageDown, &mut focus);
    assert!(state.selected_index > 0);

    state.handle_key(CommandKeyInput::PageUp, &mut focus);
    assert_eq!(state.selected_index, 0);

    let outcome = state.handle_key(CommandKeyInput::Escape, &mut focus);
    assert_eq!(outcome, CommandPaletteOutcome::Cancelled);
    assert!(!state.is_open);
    assert_eq!(focus.active_input_key(), Some(9999));
    assert_eq!(
        focus.active_field_kind(),
        Some(TextInputFieldKind::ProjectTitle)
    );

    state.open(&mut focus);
    let exec_outcome = state.handle_key(CommandKeyInput::Enter, &mut focus);
    assert!(matches!(
        exec_outcome,
        CommandPaletteOutcome::Executed { .. }
    ));
    assert_eq!(focus.active_input_key(), Some(9999));
}

#[test]
fn thousand_entry_search_completes_under_two_milliseconds() {
    let mut entries = Vec::with_capacity(1200);
    for i in 0..1200usize {
        entries.push(
            CommandEntry::new(
                format!("bench.{i}"),
                format!("合成音色预设 编号 {i:04}"),
                format!("音色库 · 分组 {}", i % 12),
                CommandCategory::Preset,
                None,
                format!("synth preset warm pad bass lead item{i}"),
                CommandPaletteTarget::LoadPreset(format!("bench_{i}")),
            )
            .with_recommended(i < 5),
        );
    }
    let registry = CommandRegistry::new(entries);
    let mru = vec!["bench.42".to_string(), "bench.777".to_string()];

    let start = Instant::now();
    let results = registry.search("warm 07", &mru, 48);
    let elapsed = start.elapsed();

    assert!(!results.is_empty());
    assert!(
        elapsed.as_secs_f64() * 1000.0 < 2.0,
        "1200-item fuzzy search took {:?}, expected < 2 ms",
        elapsed
    );
}

#[test]
fn cheatsheet_covers_four_categories_splits_keycaps_and_filters() {
    let items = build_cheatsheet_items();
    for category in ShortcutCategory::ALL {
        assert!(
            items.iter().any(|i| i.category == category),
            "missing cheatsheet category {category:?}"
        );
    }
    assert_eq!(split_key_caps("Ctrl+Shift+Z"), vec!["Ctrl", "Shift", "Z"]);
    assert_eq!(split_key_caps("Ctrl++"), vec!["Ctrl", "+"]);
    assert_eq!(split_key_caps("Ctrl+-"), vec!["Ctrl", "-"]);
    assert_eq!(split_key_caps("空格"), vec!["空格"]);

    let mut state = CommandPaletteState::default();
    state.cheatsheet_filter = "Ctrl+K".to_string();
    let filtered = state.filtered_cheatsheet();
    assert!(filtered.iter().any(|i| i.label.contains("命令面板")));
}

#[test]
fn ui_copy_catalog_contains_no_forbidden_terms() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
    ];
    for copy in UI_COPY_CATALOG {
        assert!(!copy.trim().is_empty());
        for word in forbidden {
            assert!(
                !copy.contains(word),
                "copy entry '{copy}' contains forbidden term '{word}'"
            );
        }
    }
}

#[test]
fn palette_and_cheatsheet_layout_cleanly_at_compact_and_standard_viewports() {
    for (w, h, scale) in [(1024.0_f32, 720.0_f32, 1.5_f32), (1280.0, 800.0, 1.5)] {
        let mut p_state = CommandPaletteState::default();
        p_state.is_open = true;
        p_state.set_query("导出");
        let p_app = PaletteTestApp::new(p_state, w, h, scale, false);
        let mut p_rt = AppRuntime::new(p_app, Vec2::new(w, h));
        let pr = p_rt.frame(0.0);
        assert!(pr.primitives > 0);
        let overlay = p_rt.widget_rect(KEY_PALETTE_OVERLAY).expect("overlay");
        let dialog = p_rt.widget_rect(KEY_PALETTE_DIALOG).expect("dialog");
        let scroll = p_rt
            .widget_rect(KEY_PALETTE_RESULTS_SCROLL)
            .expect("results scroll");
        assert!(dialog.origin.x >= overlay.origin.x - 0.5);
        assert!(dialog.origin.x + dialog.size.x <= overlay.origin.x + overlay.size.x + 0.5);
        assert!(dialog.origin.y + dialog.size.y <= overlay.origin.y + overlay.size.y + 0.5);
        assert!(scroll.size.y > 0.0);
        assert!(p_rt.widget_rect(KEY_PALETTE_RESULTS_LIST).is_some());

        let mut c_state = CommandPaletteState::default();
        c_state.cheatsheet_open = true;
        let c_app = PaletteTestApp::new(c_state, w, h, scale, true);
        let mut c_rt = AppRuntime::new(c_app, Vec2::new(w, h));
        let cr = c_rt.frame(0.0);
        assert!(cr.primitives > 0);
        let c_overlay = c_rt
            .widget_rect(KEY_CHEATSHEET_OVERLAY)
            .expect("cs overlay");
        let c_dialog = c_rt.widget_rect(KEY_CHEATSHEET_DIALOG).expect("cs dialog");
        assert!(c_dialog.origin.x >= c_overlay.origin.x - 0.5);
        assert!(c_dialog.origin.x + c_dialog.size.x <= c_overlay.origin.x + c_overlay.size.x + 0.5);
        assert!(c_dialog.origin.y + c_dialog.size.y <= c_overlay.origin.y + c_overlay.size.y + 0.5);
    }
}
