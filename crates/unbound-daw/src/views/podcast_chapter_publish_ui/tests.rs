use std::collections::BTreeSet;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::podcast_chapter_publish_ui::copy::{
    COPY_BTN_EXPORT_BLOCKED, COPY_CHAPTER_EMPTY, COPY_EXPORT_PENDING_HINT, UI_COPY_CATALOG,
};
use crate::views::podcast_chapter_publish_ui::{
    ComplianceStatus, MAX_COMPLIANCE_ITEMS, MAX_VISIBLE_CHAPTER_ROWS,
    PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES, PODCAST_COMBINED_MAX_PRIMITIVES,
    PODCAST_DIALOGUE_MAX_PRIMITIVES, PODCAST_WORKBENCH_HARD_CAP, PodcastChapterPublishState,
    PodcastChapterPublishView, PodcastPublishAction, PodcastPublishLayout, Point,
    PublishPlatformChoice, VoiceMacroChoice, apply_podcast_publish_action,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn center_of(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rect_is_valid(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x > 0.0
        && rect.size.y > 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_valid(*rect), "invalid rect: {rect:?}");
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_valid(*bounds), "invalid text bounds: {bounds:?}");
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for p in points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn extract_fill_key(cmd: &Draw2dCommand) -> Option<String> {
    match cmd {
        Draw2dCommand::RoundedRect { fill, .. } | Draw2dCommand::Rect { fill, .. } => {
            Some(format!("{fill:?}"))
        }
        _ => None,
    }
}

#[test]
fn full_load_stays_within_w5_and_combined_primitive_budget() {
    let state = PodcastChapterPublishState::full_load_sample();
    assert_eq!(state.chapters.len(), MAX_VISIBLE_CHAPTER_ROWS);
    assert_eq!(state.compliance_items.len(), MAX_COMPLIANCE_ITEMS);

    let bounds = Rect::new(0.0, 0.0, 1120.0, 920.0);
    let mut commands = Vec::new();
    let report = PodcastChapterPublishView::render(&state, bounds, DawThemeId::Dark, &mut commands);

    assert!(report.within_budget);
    assert_eq!(report.total_primitives, commands.len());
    assert_eq!(report.visible_chapter_count, MAX_VISIBLE_CHAPTER_ROWS);
    assert_eq!(report.visible_compliance_count, MAX_COMPLIANCE_ITEMS);
    assert!(report.total_primitives > 100);
    assert!(report.total_primitives <= PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
    assert!(
        PODCAST_DIALOGUE_MAX_PRIMITIVES + report.total_primitives
            <= PODCAST_COMBINED_MAX_PRIMITIVES
    );
    assert!(PODCAST_COMBINED_MAX_PRIMITIVES <= PODCAST_WORKBENCH_HARD_CAP);
    assert_all_commands_finite(&commands);
}

#[test]
fn all_four_themes_render_distinct_palettes_without_panic() {
    let state = PodcastChapterPublishState::full_load_sample();
    let bounds = Rect::new(0.0, 0.0, 980.0, 880.0);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];

    let mut bg_colors = BTreeSet::new();
    for theme in themes {
        let mut commands = Vec::new();
        let report = PodcastChapterPublishView::render(&state, bounds, theme, &mut commands);
        assert!(report.within_budget);
        assert!(report.total_primitives <= PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
        assert_all_commands_finite(&commands);
        let root_bg = commands.first().and_then(extract_fill_key);
        assert!(root_bg.is_some());
        if let Some(bg) = root_bg {
            bg_colors.insert(bg);
        }
    }

    assert_eq!(bg_colors.len(), themes.len());
}

#[test]
fn production_sources_have_zero_hardcoded_rgba_and_zero_forbidden_patterns() {
    let files = [
        include_str!("mod.rs"),
        include_str!("state.rs"),
        include_str!("copy.rs"),
        include_str!("render.rs"),
        include_str!("hit_test.rs"),
        include_str!("theme_bridge.rs"),
    ];
    let rgba_token = ["Draw2dColor", "::Rgba"].concat();
    let raw_mem_token = ["unsa", "fe {"].concat();
    let map_token = ["Hash", "Map"].concat();
    let set_token = ["Hash", "Set"].concat();
    let unwrap_token = [".unw", "rap("].concat();
    let expect_token = [".exp", "ect("].concat();
    let panic_token = ["pan", "ic!("].concat();

    for src in files {
        assert!(!src.contains(&rgba_token));
        assert!(!src.contains(&raw_mem_token));
        assert!(!src.contains(&map_token));
        assert!(!src.contains(&set_token));
        assert!(!src.contains(&unwrap_token));
        assert!(!src.contains(&expect_token));
        assert!(!src.contains(&panic_token));
    }
}

#[test]
fn rendered_copy_is_simplified_chinese_without_engineering_jargon() {
    let state = PodcastChapterPublishState::full_load_sample();
    let bounds = Rect::new(0.0, 0.0, 1080.0, 900.0);
    let mut commands = Vec::new();
    let _ = PodcastChapterPublishView::render(&state, bounds, DawThemeId::Dark, &mut commands);

    let forbidden = [
        "ADR-",
        "Issue",
        "PR #",
        "TODO",
        "FIXME",
        "Draw2d",
        "Vulkan",
        "SQLite",
        "LUFS",
        "dBTP",
        "podcast_studio_v1",
    ];

    let mut text_count = 0usize;
    for cmd in &commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            text_count += 1;
            for bad in forbidden {
                assert!(
                    !text.contains(bad),
                    "forbidden jargon '{bad}' found in UI text: '{text}'"
                );
            }
        }
    }
    assert!(text_count >= 40);

    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn hit_test_add_chapter_button_triggers_action() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());
    let hit =
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(layout.add_chapter_rect));
    assert_eq!(hit, Some(PodcastPublishAction::AddChapterAtPlayhead));
}

#[test]
fn hit_test_select_chapter_row_triggers_action() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());
    let second_row = &layout.chapter_rows[1];
    let hit = PodcastChapterPublishView::hit_test(&state, bounds, center_of(second_row.title_rect));
    assert_eq!(
        hit,
        Some(PodcastPublishAction::SelectChapter {
            chapter_id: String::from("chap-02"),
        })
    );
}

#[test]
fn hit_test_chapter_move_up_down_and_delete_buttons() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());
    let row = &layout.chapter_rows[1];

    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.move_up_rect)),
        Some(PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-02"),
            delta: -1,
        })
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.move_down_rect)),
        Some(PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-02"),
            delta: 1,
        })
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.delete_rect)),
        Some(PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-02"),
        })
    );
}

#[test]
fn hit_test_all_three_voice_macro_buttons() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());

    for (idx, expected) in VoiceMacroChoice::ALL.iter().enumerate() {
        let hit = PodcastChapterPublishView::hit_test(
            &state,
            bounds,
            center_of(layout.macro_button_rects[idx]),
        );
        assert_eq!(
            hit,
            Some(PodcastPublishAction::ApplyVoiceMacro { preset: *expected })
        );
    }
}

#[test]
fn hit_test_all_five_delivery_platform_buttons() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());

    for (idx, expected) in PublishPlatformChoice::ALL.iter().enumerate() {
        let hit = PodcastChapterPublishView::hit_test(
            &state,
            bounds,
            center_of(layout.platform_button_rects[idx]),
        );
        assert_eq!(
            hit,
            Some(PodcastPublishAction::SelectDeliveryPlatform {
                platform: *expected,
            })
        );
    }
}

#[test]
fn hit_test_export_package_button_triggers_action() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());
    let hit =
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(layout.export_button_rect));
    assert_eq!(hit, Some(PodcastPublishAction::TriggerPublishPackageExport));
}

#[test]
fn hit_test_outside_bounds_and_non_finite_points_return_none() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(40.0, 40.0, 900.0, 820.0);

    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, Point::new(10.0, 10.0)),
        None
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, Point::new(2000.0, 2000.0)),
        None
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, Point::new(f32::NAN, 100.0)),
        None
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, Point::new(100.0, f32::INFINITY)),
        None
    );
}

#[test]
fn apply_action_add_select_move_and_delete_chapters_deterministically() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    assert_eq!(state.chapters.len(), 3);

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::AddChapterAtPlayhead
    ));
    assert_eq!(state.chapters.len(), 4);
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-04"));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-04"),
            delta: -1,
        }
    ));
    assert_eq!(state.chapters[2].id, "chap-04");

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::SelectChapter {
            chapter_id: String::from("chap-02"),
        }
    ));
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-02"));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-02"),
        }
    ));
    assert_eq!(state.chapters.len(), 3);
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-01"));
}

#[test]
fn apply_action_switch_voice_macro_and_delivery_platform_updates_targets() {
    let mut state = PodcastChapterPublishState::sample_studio_state();

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::ApplyVoiceMacro {
            preset: VoiceMacroChoice::RadioWarmth,
        }
    ));
    assert_eq!(state.active_macro, VoiceMacroChoice::RadioWarmth);

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::SelectDeliveryPlatform {
            platform: PublishPlatformChoice::SpotifyPodcast,
        }
    ));
    assert_eq!(
        state.selected_platform,
        PublishPlatformChoice::SpotifyPodcast
    );
    assert!(state.compliance_items[0].target_text.contains("-14.0"));
}

#[test]
fn empty_chapters_renders_empty_state_hint_cleanly() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    state.chapters.clear();
    state.selected_chapter_id = None;

    let bounds = Rect::new(0.0, 0.0, 480.0, 860.0);
    let mut commands = Vec::new();
    let report =
        PodcastChapterPublishView::render(&state, bounds, DawThemeId::WarmAnalog, &mut commands);

    assert!(report.within_budget);
    assert_eq!(report.visible_chapter_count, 0);
    assert!(commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_CHAPTER_EMPTY)
    }));
}

#[test]
fn compact_side_panel_and_wide_viewports_produce_valid_geometry() {
    let state = PodcastChapterPublishState::full_load_sample();
    let viewports = [
        Rect::new(0.0, 0.0, 460.0, 960.0),
        Rect::new(20.0, 12.0, 1280.0, 900.0),
    ];

    for bounds in viewports {
        let mut commands = Vec::new();
        let report =
            PodcastChapterPublishView::render(&state, bounds, DawThemeId::Light, &mut commands);
        assert!(report.within_budget);
        assert!(report.total_primitives <= PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
        assert_all_commands_finite(&commands);

        let layout = PodcastPublishLayout::compute(
            bounds,
            state.chapters.len(),
            state.compliance_items.len(),
        );
        assert_eq!(
            PodcastChapterPublishView::hit_test(
                &state,
                bounds,
                center_of(layout.chapter_rows[23].title_rect)
            ),
            Some(PodcastPublishAction::SelectChapter {
                chapter_id: String::from("chap-24"),
            })
        );
    }
}

#[test]
fn export_blocked_state_renders_pending_copy_and_refuses_export_action() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    state.compliance_items[0].status = ComplianceStatus::Fail;
    state.export_ready = false;

    let bounds = Rect::new(0.0, 0.0, 1020.0, 860.0);
    let mut commands = Vec::new();
    let report =
        PodcastChapterPublishView::render(&state, bounds, DawThemeId::HighContrast, &mut commands);

    assert!(report.within_budget);
    assert!(commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_BTN_EXPORT_BLOCKED)
    }));
    assert!(commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_EXPORT_PENDING_HINT)
    }));
    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::TriggerPublishPackageExport
    ));
}
