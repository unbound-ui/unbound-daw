use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};

use crate::views::course_i18n_studio_ui::copy::{UI_COPY_CATALOG, format_coverage_pct_zh};
use crate::views::course_i18n_studio_ui::layout::compute_course_i18n_studio_layout;
use crate::views::course_i18n_studio_ui::render::{
    build_course_i18n_studio_commands_with_stats, hit_test_course_i18n_studio,
};
use crate::views::course_i18n_studio_ui::state::{
    AssertionStatus, COURSE_I18N_STUDIO_MAX_PRIMITIVES, CourseI18nStudioAction,
    CourseI18nStudioState, EDUHUB_COMBINED_BUDGET_LIMIT, LocaleTag, MAX_VISIBLE_ROWS, StudioTab,
    TEMPLATE_HUB_BUDGET_REFERENCE_PRIMITIVES, TermDomain, TermIssueKind,
};
use crate::views::course_i18n_studio_ui::theme_bridge::CourseI18nStudioColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn assert_rect_inside(rect: Rect, bounds: Vec2) {
    assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
    assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
    assert!(rect.origin.x >= -0.5);
    assert!(rect.origin.y >= -0.5);
    assert!(rect.origin.x + rect.size.x <= bounds.x + 0.5);
    assert!(rect.origin.y + rect.size.y <= bounds.y + 0.5);
}

#[test]
fn primitive_budget_holds_across_viewports_and_tabs() {
    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
    ];
    for tab in [StudioTab::Course, StudioTab::Terminology] {
        for expanded in [false, true] {
            let mut state = CourseI18nStudioState::new(DawThemeId::Dark);
            state.active_tab = tab;
            state.hint_expanded = expanded;
            for vp in viewports {
                let (cmds, stats) = build_course_i18n_studio_commands_with_stats(&state, vp);
                assert!(!cmds.is_empty());
                assert!(stats.total_primitives <= COURSE_I18N_STUDIO_MAX_PRIMITIVES);
                assert!(
                    TEMPLATE_HUB_BUDGET_REFERENCE_PRIMITIVES + stats.total_primitives
                        <= EDUHUB_COMBINED_BUDGET_LIMIT
                );
                assert!(stats.visible_rows <= MAX_VISIBLE_ROWS);
                assert!(stats.frame_primitives <= 80);
                assert!(stats.bar_primitives <= 120);
                assert!(stats.row_primitives <= 588);
                assert!(stats.bottom_panel_primitives <= 112);
            }
        }
    }
}

#[test]
fn all_four_themes_have_distinct_palettes_and_readable_contrast() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut backgrounds = Vec::new();
    for theme_id in themes {
        let colors = CourseI18nStudioColors::for_theme(theme_id);
        let ratio = contrast_ratio(colors.text_primary, colors.card_bg);
        assert!(ratio >= 3.0);
        backgrounds.push(colors.backdrop_base);
    }
    assert!(backgrounds[0] != backgrounds[1]);
    assert!(backgrounds[0] != backgrounds[2]);
    assert!(backgrounds[0] != backgrounds[3]);
}

#[test]
fn copy_catalog_is_non_empty_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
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
fn tab_switching_and_hint_toggle_update_state() {
    let mut state = CourseI18nStudioState::new(DawThemeId::Dark);
    assert_eq!(state.active_tab, StudioTab::Course);
    assert!(!state.hint_expanded);

    state.apply_action(CourseI18nStudioAction::ToggleHint);
    assert!(state.hint_expanded);

    state.apply_action(CourseI18nStudioAction::SwitchTab(StudioTab::Terminology));
    assert_eq!(state.active_tab, StudioTab::Terminology);

    state.apply_action(CourseI18nStudioAction::SwitchTab(StudioTab::Course));
    state.apply_action(CourseI18nStudioAction::SelectLesson(1));
    assert_eq!(state.active_lesson_idx, 1);
    assert!(!state.hint_expanded);
}

#[test]
fn assertion_toggling_updates_earned_score() {
    let mut state = CourseI18nStudioState::new(DawThemeId::Dark);
    let before = state.total_earned_points();
    state.apply_action(CourseI18nStudioAction::ToggleAssertion(2));
    let after = state.total_earned_points();
    assert!(after > before);
    if let Some(lesson) = state.active_lesson() {
        assert_eq!(lesson.assertions[2].status, AssertionStatus::Passed);
    }
}

#[test]
fn coverage_bps_reflects_missing_translations() {
    let state = CourseI18nStudioState::new(DawThemeId::Dark);
    assert_eq!(state.coverage_bps(LocaleTag::ZhCn), 10_000);
    assert_eq!(state.coverage_bps(LocaleTag::ZhTw), 10_000);
    assert!(state.coverage_bps(LocaleTag::JaJp) < 10_000);
    assert!(state.coverage_bps(LocaleTag::DeDe) < 10_000);
    let formatted = format_coverage_pct_zh(state.coverage_bps(LocaleTag::JaJp));
    assert!(formatted.contains('%'));
}

#[test]
fn domain_filter_narrows_entries_across_all_domains() {
    let mut state = CourseI18nStudioState::new(DawThemeId::Dark);
    let all_count = state.filtered_term_indices().len();
    assert!(all_count >= 8);
    for domain in TermDomain::ALL {
        state.apply_action(CourseI18nStudioAction::FilterDomain(Some(domain)));
        let filtered = state.filtered_term_indices();
        assert!(!filtered.is_empty());
        assert!(filtered.len() < all_count);
    }
    state.apply_action(CourseI18nStudioAction::FilterDomain(None));
    assert_eq!(state.filtered_term_indices().len(), all_count);
}

#[test]
fn issue_detection_highlights_missing_mismatch_and_forbidden() {
    let state = CourseI18nStudioState::new(DawThemeId::Dark);
    let (missing_ja, _, _) = state.issue_counts(LocaleTag::JaJp);
    assert!(missing_ja >= 1);
    let (_, mismatch_en, forbidden_en) = state.issue_counts(LocaleTag::EnUs);
    assert!(mismatch_en >= 1);
    assert!(forbidden_en >= 1);
    assert_eq!(
        state.terms[1].detect_issue(LocaleTag::EnUs),
        TermIssueKind::PlaceholderMismatch
    );
    assert_eq!(
        state.terms[3].detect_issue(LocaleTag::EnUs),
        TermIssueKind::ForbiddenVariant
    );
}

#[test]
fn interpolation_preview_replaces_placeholders() {
    let mut state = CourseI18nStudioState::new(DawThemeId::Dark);
    state.active_locale = LocaleTag::ZhCn;
    state.selected_term_idx = 0;
    state.preview_param_value = "128 BPM".to_string();
    let preview = state.interpolate_preview().unwrap_or_default();
    assert!(preview.contains("128 BPM"));
    assert!(!preview.contains("{tempo}"));
}

#[test]
fn hit_testing_matches_tabs_hint_and_locale_controls() {
    let mut state = CourseI18nStudioState::new(DawThemeId::Dark);
    let vp = Vec2::new(1920.0, 1080.0);
    let layout = compute_course_i18n_studio_layout(&state, vp);

    let term_tab_center = Vec2::new(
        layout.tab_term_rect.origin.x + layout.tab_term_rect.size.x * 0.5,
        layout.tab_term_rect.origin.y + layout.tab_term_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_course_i18n_studio(&state, vp, term_tab_center),
        CourseI18nStudioAction::SwitchTab(StudioTab::Terminology)
    );

    let hint_center = Vec2::new(
        layout.hint_toggle_rect.origin.x + layout.hint_toggle_rect.size.x * 0.5,
        layout.hint_toggle_rect.origin.y + layout.hint_toggle_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_course_i18n_studio(&state, vp, hint_center),
        CourseI18nStudioAction::ToggleHint
    );

    state.active_tab = StudioTab::Terminology;
    let term_layout = compute_course_i18n_studio_layout(&state, vp);
    let de_rect = term_layout.locale_rects[4];
    let de_center = Vec2::new(
        de_rect.origin.x + de_rect.size.x * 0.5,
        de_rect.origin.y + de_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_course_i18n_studio(&state, vp, de_center),
        CourseI18nStudioAction::SwitchLocale(LocaleTag::DeDe)
    );
}

#[test]
fn layout_clamps_within_viewport_and_handles_invalid_inputs() {
    let state = CourseI18nStudioState::new(DawThemeId::Light);
    let vp = Vec2::new(1280.0, 720.0);
    let layout = compute_course_i18n_studio_layout(&state, vp);
    assert_rect_inside(layout.root_panel, vp);
    assert_rect_inside(layout.header_rect, vp);
    assert_rect_inside(layout.bottom_panel_rect, vp);

    let nan_action = hit_test_course_i18n_studio(
        &state,
        Vec2::new(f32::NAN, -10.0),
        Vec2::new(f32::NAN, f32::INFINITY),
    );
    assert_eq!(nan_action, CourseI18nStudioAction::None);
}

#[test]
fn source_hygiene_redlines_are_clean() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/course_i18n_studio_ui");
    let banned = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
        ["/", "/"].concat(),
        ["/", "*"].concat(),
    ];
    let entries = match fs::read_dir(&dir) {
        Ok(iter) => iter,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for needle in &banned {
            assert!(
                !content.contains(needle.as_str()),
                "forbidden token found in {:?}",
                path
            );
        }
    }
}
