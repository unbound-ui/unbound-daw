use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::interactive_guide_cheatsheet_ui::cheatsheet_modal::compute_cheatsheet_modal_layout;
use crate::views::interactive_guide_cheatsheet_ui::copy::UI_COPY_CATALOG;
use crate::views::interactive_guide_cheatsheet_ui::guide_overlay::compute_guide_overlay_layout;
use crate::views::interactive_guide_cheatsheet_ui::render::{
    build_interactive_guide_cheatsheet_commands_with_stats, hit_test_interactive_guide_cheatsheet,
};
use crate::views::interactive_guide_cheatsheet_ui::state::{
    CheatsheetTriggerKey, GUIDE_CHEATSHEET_MAX_PRIMITIVES, GuideCheatsheetAction,
    GuideCheatsheetEvent, GuideStepStatus, GuideTrackKind, InteractiveGuideCheatsheetState,
    KeyPlatform, LAUNCHPAD_BUDGET_REFERENCE_PRIMITIVES, ONBOARD_COMBINED_BUDGET_LIMIT,
    ShortcutCategory, WORKSPACE_COMBINED_HARD_CEILING,
};
use crate::views::interactive_guide_cheatsheet_ui::theme_bridge::GuideCheatsheetColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn assert_rect_within_viewport(rect: Rect, viewport: Vec2) {
    assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
    assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
    assert!(rect.origin.x >= -0.5, "x out of bounds: {}", rect.origin.x);
    assert!(rect.origin.y >= -0.5, "y out of bounds: {}", rect.origin.y);
    assert!(
        rect.origin.x + rect.size.x <= viewport.x + 0.5,
        "right out of bounds: {} > {}",
        rect.origin.x + rect.size.x,
        viewport.x
    );
    assert!(
        rect.origin.y + rect.size.y <= viewport.y + 0.5,
        "bottom out of bounds: {} > {}",
        rect.origin.y + rect.size.y,
        viewport.y
    );
}

#[test]
fn guide_step_progression_skip_back_dismiss_and_reset() {
    let mut state = InteractiveGuideCheatsheetState::new(DawThemeId::Dark);
    assert_eq!(state.guide_steps.len(), 20);
    assert_eq!(state.shortcuts.len(), 48);
    assert_eq!(state.active_step_position(), (1, 5));
    assert_eq!(
        state.completion_ratio_bps(GuideTrackKind::FirstSound5Min),
        0
    );

    assert!(
        state.apply_action(GuideCheatsheetAction::ReportTriggerEvent(
            "transport.play".to_owned()
        ))
    );
    assert_eq!(state.active_step_position(), (2, 5));
    assert_eq!(
        state.completion_ratio_bps(GuideTrackKind::FirstSound5Min),
        2_000
    );

    assert!(
        !state.apply_action(GuideCheatsheetAction::ReportTriggerEvent(
            "transport.play".to_owned()
        ))
    );
    assert_eq!(state.active_step_position(), (2, 5));

    assert!(state.apply_action(GuideCheatsheetAction::SkipActiveStep));
    assert_eq!(state.active_step_position(), (3, 5));
    assert_eq!(
        state.step_statuses.get("first_sound_2").copied(),
        Some(GuideStepStatus::Skipped)
    );

    assert!(state.apply_action(GuideCheatsheetAction::PreviousStep));
    assert_eq!(state.active_step_position(), (2, 5));

    assert!(state.apply_action(GuideCheatsheetAction::DismissGuide));
    assert!(!state.guide_visible);
    assert!(state.guide_dismissed);

    assert!(state.apply_action(GuideCheatsheetAction::ReopenGuide));
    assert!(state.guide_visible);
    assert!(!state.guide_dismissed);

    assert!(state.apply_action(GuideCheatsheetAction::ResetGuideTrack(
        GuideTrackKind::FirstSound5Min
    )));
    assert_eq!(state.active_step_position(), (1, 5));
    assert_eq!(
        state.completion_ratio_bps(GuideTrackKind::FirstSound5Min),
        0
    );

    for _ in 0..5 {
        assert!(state.apply_action(GuideCheatsheetAction::CompleteActiveStep));
    }
    assert!(state.active_step().is_none());
    assert_eq!(
        state.completion_ratio_bps(GuideTrackKind::FirstSound5Min),
        10_000
    );
    let events = state.take_events();
    assert!(events.iter().any(|e| matches!(
        e,
        GuideCheatsheetEvent::GuideTrackFinished {
            track: GuideTrackKind::FirstSound5Min
        }
    )));
}

#[test]
fn cheatsheet_f1_question_escape_toggle_and_platform_switch() {
    let mut state = InteractiveGuideCheatsheetState::new(DawThemeId::WarmAnalog);
    assert!(!state.cheatsheet_visible);

    assert!(
        state.apply_action(GuideCheatsheetAction::ToggleCheatsheetByHotkey(
            CheatsheetTriggerKey::F1
        ))
    );
    assert!(state.cheatsheet_visible);

    assert!(
        state.apply_action(GuideCheatsheetAction::ToggleCheatsheetByHotkey(
            CheatsheetTriggerKey::Escape
        ))
    );
    assert!(!state.cheatsheet_visible);

    assert!(
        state.apply_action(GuideCheatsheetAction::ToggleCheatsheetByHotkey(
            CheatsheetTriggerKey::QuestionMark
        ))
    );
    assert!(state.cheatsheet_visible);

    assert_eq!(state.platform, KeyPlatform::WinLinux);
    assert!(state.apply_action(GuideCheatsheetAction::TogglePlatform));
    assert_eq!(state.platform, KeyPlatform::MacOs);

    let step = state
        .guide_steps
        .iter()
        .find(|s| s.step_id == "first_sound_5");
    assert_eq!(
        step.and_then(|s| s.shortcut_for_platform(KeyPlatform::WinLinux)),
        Some("Ctrl+S")
    );
    assert_eq!(
        step.and_then(|s| s.shortcut_for_platform(KeyPlatform::MacOs)),
        Some("⌘+S")
    );
}

#[test]
fn cheatsheet_category_filter_and_chinese_or_key_search() {
    let mut state = InteractiveGuideCheatsheetState::new(DawThemeId::Light);
    assert_eq!(state.filtered_shortcuts().len(), 48);
    assert_eq!(state.total_cheatsheet_pages(), 2);

    for cat in ShortcutCategory::ALL {
        assert!(state.apply_action(GuideCheatsheetAction::SelectShortcutCategory(Some(cat))));
        let hits = state.filtered_shortcuts();
        assert_eq!(hits.len(), 8);
        assert!(
            hits.iter()
                .all(|h| state.shortcuts[h.entry_index].category == cat)
        );
    }

    assert!(state.apply_action(GuideCheatsheetAction::SelectShortcutCategory(None)));
    assert!(state.apply_action(GuideCheatsheetAction::SetSearchQuery("量化".to_owned())));
    let q_hits = state.filtered_shortcuts();
    assert!(!q_hits.is_empty());
    assert!(q_hits[0].matched_by_query);
    assert_eq!(
        state.shortcuts[q_hits[0].entry_index].entry_id,
        "pr_quantize"
    );

    assert!(state.apply_action(GuideCheatsheetAction::SetSearchQuery("Ctrl+Z".to_owned())));
    let ctrl_z_hits = state.filtered_shortcuts();
    assert!(!ctrl_z_hits.is_empty());
    assert_eq!(
        state.shortcuts[ctrl_z_hits[0].entry_index].entry_id,
        "ar_undo"
    );

    assert!(state.apply_action(GuideCheatsheetAction::SetSearchQuery("Space".to_owned())));
    let space_hits = state.filtered_shortcuts();
    assert!(!space_hits.is_empty());
    assert_eq!(
        state.shortcuts[space_hits[0].entry_index].entry_id,
        "tr_play"
    );

    assert!(state.apply_action(GuideCheatsheetAction::ClearSearchQuery));
    assert_eq!(state.filtered_shortcuts().len(), 48);
}

#[test]
fn pointer_hit_testing_for_guide_and_cheatsheet_controls() {
    let vp = Vec2::new(1600.0, 900.0);
    let mut state = InteractiveGuideCheatsheetState::new(DawThemeId::Dark);
    let anchor = state.active_target_anchor_rect(vp);
    let guide_layout = compute_guide_overlay_layout(vp, anchor);

    let complete_center = Vec2::new(
        guide_layout.btn_complete_rect.origin.x + guide_layout.btn_complete_rect.size.x * 0.5,
        guide_layout.btn_complete_rect.origin.y + guide_layout.btn_complete_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_interactive_guide_cheatsheet(&state, vp, complete_center),
        Some(GuideCheatsheetAction::CompleteActiveStep)
    );

    let skip_center = Vec2::new(
        guide_layout.btn_skip_rect.origin.x + guide_layout.btn_skip_rect.size.x * 0.5,
        guide_layout.btn_skip_rect.origin.y + guide_layout.btn_skip_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_interactive_guide_cheatsheet(&state, vp, skip_center),
        Some(GuideCheatsheetAction::SkipActiveStep)
    );

    let dismiss_center = Vec2::new(
        guide_layout.btn_dismiss_rect.origin.x + guide_layout.btn_dismiss_rect.size.x * 0.5,
        guide_layout.btn_dismiss_rect.origin.y + guide_layout.btn_dismiss_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_interactive_guide_cheatsheet(&state, vp, dismiss_center),
        Some(GuideCheatsheetAction::DismissGuide)
    );

    state.apply_action(GuideCheatsheetAction::SetCheatsheetVisible(true));
    let modal_layout = compute_cheatsheet_modal_layout(vp);

    let mac_center = Vec2::new(
        modal_layout.platform_mac_rect.origin.x + modal_layout.platform_mac_rect.size.x * 0.5,
        modal_layout.platform_mac_rect.origin.y + modal_layout.platform_mac_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_interactive_guide_cheatsheet(&state, vp, mac_center),
        Some(GuideCheatsheetAction::SetPlatform(KeyPlatform::MacOs))
    );

    let transport_tab = modal_layout.tab_rects[1];
    let tab_center = Vec2::new(
        transport_tab.origin.x + transport_tab.size.x * 0.5,
        transport_tab.origin.y + transport_tab.size.y * 0.5,
    );
    assert_eq!(
        hit_test_interactive_guide_cheatsheet(&state, vp, tab_center),
        Some(GuideCheatsheetAction::SelectShortcutCategory(Some(
            ShortcutCategory::Transport
        )))
    );

    let close_center = Vec2::new(
        modal_layout.close_btn_rect.origin.x + modal_layout.close_btn_rect.size.x * 0.5,
        modal_layout.close_btn_rect.origin.y + modal_layout.close_btn_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_interactive_guide_cheatsheet(&state, vp, close_center),
        Some(GuideCheatsheetAction::SetCheatsheetVisible(false))
    );
}

#[test]
fn all_four_themes_wcag_contrast_and_distinct_palettes() {
    let mut panel_colors = Vec::new();
    for theme in DawThemeId::ALL {
        let colors = GuideCheatsheetColors::for_theme(theme);
        panel_colors.push(colors.panel_bg);
        let body_ratio = contrast_ratio(colors.text_primary, colors.card_bg);
        let min_ratio = if theme == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(
            body_ratio >= min_ratio,
            "theme {:?} contrast {:.2} < {:.2}",
            theme,
            body_ratio,
            min_ratio
        );
    }
    for i in 0..panel_colors.len() {
        for j in (i + 1)..panel_colors.len() {
            assert_ne!(panel_colors[i], panel_colors[j]);
        }
    }
}

#[test]
fn full_load_all_four_themes_and_viewports_under_primitive_budget() {
    let combined = LAUNCHPAD_BUDGET_REFERENCE_PRIMITIVES + GUIDE_CHEATSHEET_MAX_PRIMITIVES;
    assert!(combined <= ONBOARD_COMBINED_BUDGET_LIMIT);
    assert!(combined <= WORKSPACE_COMBINED_HARD_CEILING);

    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1440.0, 900.0),
        Vec2::new(1600.0, 900.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(2560.0, 1440.0),
    ];

    for theme in DawThemeId::ALL {
        let state = InteractiveGuideCheatsheetState::new_full_load_sample(theme);
        for vp in viewports {
            let (cmds, stats) = build_interactive_guide_cheatsheet_commands_with_stats(&state, vp);
            assert!(stats.guide_primitives > 0);
            assert!(stats.cheatsheet_primitives > 0);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(
                stats.total_primitives <= GUIDE_CHEATSHEET_MAX_PRIMITIVES,
                "theme {:?} viewport {:?} exceeded budget: {} > {}",
                theme,
                vp,
                stats.total_primitives,
                GUIDE_CHEATSHEET_MAX_PRIMITIVES
            );
            for cmd in &cmds {
                match cmd {
                    Draw2dCommand::Rect { rect, .. }
                    | Draw2dCommand::RoundedRect { rect, .. }
                    | Draw2dCommand::Text { bounds: rect, .. } => {
                        assert_rect_within_viewport(*rect, vp);
                    }
                    Draw2dCommand::Line { start, end, .. } => {
                        assert!(start.x >= -0.5 && start.x <= vp.x + 0.5);
                        assert!(start.y >= -0.5 && start.y <= vp.y + 0.5);
                        assert!(end.x >= -0.5 && end.x <= vp.x + 0.5);
                        assert!(end.y >= -0.5 && end.y <= vp.y + 0.5);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn search_highlight_and_platform_switch_update_draw_commands() {
    let vp = Vec2::new(1600.0, 900.0);
    let mut state = InteractiveGuideCheatsheetState::new_full_load_sample(DawThemeId::Dark);

    let (cmds_base, stats_base) =
        build_interactive_guide_cheatsheet_commands_with_stats(&state, vp);
    assert_eq!(stats_base.highlighted_shortcut_cards, 0);

    assert!(state.apply_action(GuideCheatsheetAction::SetSearchQuery("撤销".to_owned())));
    let (cmds_search, stats_search) =
        build_interactive_guide_cheatsheet_commands_with_stats(&state, vp);
    assert!(stats_search.highlighted_shortcut_cards >= 1);
    assert!(cmds_search.iter().any(|c| match c {
        Draw2dCommand::Text { text, .. } => text.contains("Ctrl+Z"),
        _ => false,
    }));

    assert!(state.apply_action(GuideCheatsheetAction::SetPlatform(KeyPlatform::MacOs)));
    let (cmds_mac, _) = build_interactive_guide_cheatsheet_commands_with_stats(&state, vp);
    assert!(cmds_mac.iter().any(|c| match c {
        Draw2dCommand::Text { text, .. } => text.contains("⌘+Z"),
        _ => false,
    }));
    assert_ne!(cmds_base.len(), cmds_mac.len());
}

#[test]
fn ui_copy_catalog_simplified_chinese_and_zero_jargon_guard() {
    let forbidden_jargon = [
        "TODO",
        "FIXME",
        "Draw2d",
        "Rgba",
        "ViewModel",
        "ONBOARD-",
        "Wave-",
        "RFC",
        "unwrap",
        "panic",
    ];
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy key {key} must contain Simplified Chinese: {value}"
        );
        for banned in forbidden_jargon {
            assert!(
                !value.contains(banned),
                "copy key {key} contains forbidden jargon {banned}: {value}"
            );
        }
    }
}

#[test]
fn static_source_redline_guard_zero_rgba_comments_unsafe_hashmap_unwrap() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/interactive_guide_cheatsheet_ui");
    let prod_files = [
        "mod.rs",
        "state.rs",
        "copy.rs",
        "theme_bridge.rs",
        "guide_overlay.rs",
        "cheatsheet_modal.rs",
        "render.rs",
    ];
    let slash_slash = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let rgba_token = format!("{}{}", "Draw2dColor::", "Rgba");
    let unsafe_token = format!("{}{}", "uns", "afe ");
    let extern_token = format!("{}{}", "ext", "ern ");
    let hashmap_token = format!("{}{}", "Hash", "Map");
    let hashset_token = format!("{}{}", "Hash", "Set");
    let unwrap_token = format!("{}{}", ".unw", "rap(");
    let expect_token = format!("{}{}", ".exp", "ect(");
    let panic_token = format!("{}{}", "pan", "ic!(");

    for filename in prod_files {
        let path = dir.join(filename);
        let content = fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.is_empty(), "missing file {}", filename);
        assert!(!content.contains(&slash_slash), "comment // in {filename}");
        assert!(!content.contains(&block_open), "comment /* in {filename}");
        assert!(!content.contains(&block_close), "comment */ in {filename}");
        assert!(
            !content.contains(&rgba_token),
            "Draw2dColor::Rgba in {filename}"
        );
        assert!(!content.contains(&unsafe_token), "unsafe in {filename}");
        assert!(!content.contains(&extern_token), "extern in {filename}");
        assert!(!content.contains(&hashmap_token), "HashMap in {filename}");
        assert!(!content.contains(&hashset_token), "HashSet in {filename}");
        assert!(!content.contains(&unwrap_token), "unwrap() in {filename}");
        assert!(!content.contains(&expect_token), "expect() in {filename}");
        assert!(!content.contains(&panic_token), "panic!() in {filename}");
    }
}
