use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::score_page_preview_ui::copy::{
    COPY_AUDITION_ACTIVE, COPY_EMPTY_PAGES, COPY_NEXT_PAGE, COPY_PREV_PAGE, COPY_TOGGLE_MARGINS,
    COPY_TOGGLE_MEASURES, COPY_VIEW_TITLE, COPY_ZOOM_FIT_PAGE, UI_COPY_CATALOG,
    format_active_measure_zh, format_budget_status_zh, format_page_indicator_zh,
};
use crate::views::score_page_preview_ui::render::{
    build_score_page_preview_frame, handle_preview_pointer_down,
};
use crate::views::score_page_preview_ui::state::{
    MAX_PREVIEW_DRAW2D_PRIMITIVES, PreviewZoomMode, ScorePagePreviewAction,
    ScorePagePreviewLayout, ScorePagePreviewState, apply_preview_action,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn default_viewport() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 800.0)
}

fn contains_text(commands: &[Draw2dCommand], needle: &str) -> bool {
    commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

#[test]
fn all_four_themes_render_within_budget() {
    let state = ScorePagePreviewState::default_demo();
    for theme_id in DawThemeId::ALL {
        let frame = build_score_page_preview_frame(&state, default_viewport(), theme_id);
        assert!(frame.budget.within_budget);
        assert!(frame.budget.primitives_emitted > 0);
        assert!(frame.budget.primitives_emitted <= MAX_PREVIEW_DRAW2D_PRIMITIVES);
        assert_eq!(frame.commands.len(), frame.budget.primitives_emitted);
        assert_eq!(frame.theme_id, theme_id);
    }
}

#[test]
fn empty_state_renders_empty_copy() {
    let state = ScorePagePreviewState::empty();
    let frame = build_score_page_preview_frame(&state, default_viewport(), DawThemeId::Dark);
    assert!(frame.budget.within_budget);
    assert!(contains_text(&frame.commands, COPY_EMPTY_PAGES));
}

#[test]
fn page_navigation_bounds_and_clamping() {
    let mut state = ScorePagePreviewState::new(3);
    assert_eq!(state.current_page, 0);
    assert!(!state.prev_page());
    assert_eq!(state.current_page, 0);
    assert!(state.next_page());
    assert_eq!(state.current_page, 1);
    assert!(state.next_page());
    assert_eq!(state.current_page, 2);
    assert!(!state.next_page());
    assert_eq!(state.current_page, 2);
    assert!(state.go_to_page(99));
    assert_eq!(state.current_page, 2);
    assert!(state.go_to_page(0));
    assert_eq!(state.current_page, 0);
}

#[test]
fn set_total_pages_clamps_current_page() {
    let mut state = ScorePagePreviewState::new(5);
    assert!(state.go_to_page(4));
    state.set_total_pages(2);
    assert_eq!(state.current_page, 1);
    state.set_total_pages(0);
    assert_eq!(state.current_page, 0);
    assert_eq!(state.current_page_one_based(), 0);
    assert_eq!(state.first_measure_on_current_page(), 0);
    assert_eq!(state.last_measure_on_current_page(), 0);
}

#[test]
fn zoom_mode_cycling_and_multipliers() {
    let mut mode = PreviewZoomMode::FitPage;
    assert_eq!(mode.fixed_multiplier(), None);
    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::FitWidth);
    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::Percent100);
    assert_eq!(mode.fixed_multiplier(), Some(1.0));
    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::Percent150);
    assert_eq!(mode.fixed_multiplier(), Some(1.5));
    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::FitPage);
    assert_eq!(PreviewZoomMode::FitPage.zoom_out(), PreviewZoomMode::FitPage);
    assert_eq!(PreviewZoomMode::Percent150.zoom_in(), PreviewZoomMode::Percent150);
}

#[test]
fn margin_guides_toggle_updates_primitive_count() {
    let mut state = ScorePagePreviewState::default_demo();
    state.show_margin_guides = true;
    let with_guides =
        build_score_page_preview_frame(&state, default_viewport(), DawThemeId::Light);
    state.toggle_margin_guides();
    assert!(!state.show_margin_guides);
    let without_guides =
        build_score_page_preview_frame(&state, default_viewport(), DawThemeId::Light);
    assert!(with_guides.budget.primitives_emitted > without_guides.budget.primitives_emitted);
}

#[test]
fn measure_numbers_toggle_updates_primitive_count() {
    let mut state = ScorePagePreviewState::default_demo();
    state.show_measure_numbers = true;
    let with_numbers =
        build_score_page_preview_frame(&state, default_viewport(), DawThemeId::WarmAnalog);
    state.toggle_measure_numbers();
    assert!(!state.show_measure_numbers);
    let without_numbers =
        build_score_page_preview_frame(&state, default_viewport(), DawThemeId::WarmAnalog);
    assert!(with_numbers.budget.primitives_emitted > without_numbers.budget.primitives_emitted);
}

#[test]
fn active_measure_shows_audition_copy() {
    let mut state = ScorePagePreviewState::new(2);
    state.set_active_measure(Some(3));
    let frame =
        build_score_page_preview_frame(&state, default_viewport(), DawThemeId::HighContrast);
    assert!(contains_text(&frame.commands, COPY_AUDITION_ACTIVE));
    assert!(contains_text(&frame.commands, "第 3 小节"));
}

#[test]
fn pointer_hit_testing_triggers_expected_actions() {
    let mut state = ScorePagePreviewState::new(4);
    let vp = default_viewport();
    let layout = ScorePagePreviewLayout::compute(vp, &state);

    let next_action = handle_preview_pointer_down(
        &mut state,
        vp,
        layout.next_button_rect.origin.x + 10.0,
        layout.next_button_rect.origin.y + 10.0,
    );
    assert_eq!(next_action, Some(ScorePagePreviewAction::NextPage));
    assert_eq!(state.current_page, 1);

    let prev_action = handle_preview_pointer_down(
        &mut state,
        vp,
        layout.prev_button_rect.origin.x + 10.0,
        layout.prev_button_rect.origin.y + 10.0,
    );
    assert_eq!(prev_action, Some(ScorePagePreviewAction::PrevPage));
    assert_eq!(state.current_page, 0);

    let zoom_action = handle_preview_pointer_down(
        &mut state,
        vp,
        layout.zoom_button_rect.origin.x + 10.0,
        layout.zoom_button_rect.origin.y + 10.0,
    );
    assert_eq!(zoom_action, Some(ScorePagePreviewAction::CycleZoom));
    assert_eq!(state.zoom_mode, PreviewZoomMode::FitWidth);

    let margins_action = handle_preview_pointer_down(
        &mut state,
        vp,
        layout.margins_button_rect.origin.x + 10.0,
        layout.margins_button_rect.origin.y + 10.0,
    );
    assert_eq!(margins_action, Some(ScorePagePreviewAction::ToggleMarginGuides));
    assert!(!state.show_margin_guides);

    let measures_action = handle_preview_pointer_down(
        &mut state,
        vp,
        layout.measures_button_rect.origin.x + 10.0,
        layout.measures_button_rect.origin.y + 10.0,
    );
    assert_eq!(measures_action, Some(ScorePagePreviewAction::ToggleMeasureNumbers));
    assert!(!state.show_measure_numbers);
}

#[test]
fn layout_handles_zero_and_non_finite_viewport() {
    let state = ScorePagePreviewState::default_demo();
    let zero_layout = ScorePagePreviewLayout::compute(Rect::new(0.0, 0.0, 0.0, 0.0), &state);
    assert_eq!(zero_layout.pixels_per_mm, 0.0);

    let nan_layout = ScorePagePreviewLayout::compute(
        Rect::new(f32::NAN, f32::INFINITY, -10.0, f32::NAN),
        &state,
    );
    assert!(nan_layout.viewport.origin.x.is_finite());
    assert!(nan_layout.viewport.size.x >= 0.0);
    assert!(nan_layout.viewport.size.y >= 0.0);
    assert!(!ScorePagePreviewLayout::contains_point(
        nan_layout.next_button_rect,
        f32::NAN,
        10.0,
    ));
}

#[test]
fn copy_catalog_contains_required_chinese_phrases() {
    let required = [
        COPY_VIEW_TITLE,
        COPY_PREV_PAGE,
        COPY_NEXT_PAGE,
        COPY_ZOOM_FIT_PAGE,
        COPY_TOGGLE_MARGINS,
        COPY_TOGGLE_MEASURES,
        COPY_AUDITION_ACTIVE,
        COPY_EMPTY_PAGES,
    ];
    for phrase in required {
        assert!(UI_COPY_CATALOG.contains(&phrase));
    }
    assert!(!UI_COPY_CATALOG.is_empty());
}

#[test]
fn copy_catalog_has_no_ascii_letters() {
    for entry in UI_COPY_CATALOG {
        assert!(
            !entry.chars().any(|ch| ch.is_ascii_alphabetic()),
            "unexpected latin char in copy: {entry}",
        );
    }
}

#[test]
fn transparent_colors_use_token_none() {
    let state = ScorePagePreviewState::default_demo();
    let frame = build_score_page_preview_frame(&state, default_viewport(), DawThemeId::Dark);
    let has_token_none = frame.commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Rect { fill, stroke, .. }
        | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
            *fill == Draw2dColor::Token(Token::NONE) || *stroke == Draw2dColor::Token(Token::NONE)
        }
        _ => false,
    });
    assert!(has_token_none);
}

#[test]
fn format_helpers_clamp_and_apply_actions() {
    assert_eq!(format_page_indicator_zh(0, 0), COPY_EMPTY_PAGES);
    assert_eq!(format_page_indicator_zh(9, 4), "第 4/4 页");
    assert_eq!(format_active_measure_zh(0), "正在试听 · 第 1 小节");
    assert!(format_budget_status_zh(120, 1150, true).contains("120/1150"));
    assert!(format_budget_status_zh(1200, 1150, false).contains("1200/1150"));

    let mut state = ScorePagePreviewState::new(3);
    assert!(apply_preview_action(
        &mut state,
        ScorePagePreviewAction::SetActiveMeasure(Some(0)),
    ));
    assert_eq!(state.active_measure, Some(1));
    assert!(!apply_preview_action(
        &mut state,
        ScorePagePreviewAction::SetActiveMeasure(Some(1)),
    ));
}
