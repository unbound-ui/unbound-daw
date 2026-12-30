mod views {
    pub use unbound_daw::views::studio_theme;
    #[path = "../src/views/score_page_preview_ui/mod.rs"]
    pub mod score_page_preview_ui;
}

use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use views::score_page_preview_ui::copy::{
    COPY_AUDITION_ACTIVE, COPY_BINDING_GUTTER, COPY_BUDGET_CLAMPED, COPY_BUDGET_NORMAL,
    COPY_EMPTY_HINT, COPY_EMPTY_PAGES, COPY_FOOTER_HINT, COPY_HEADER_SUBTITLE, COPY_MARGIN_GUIDE,
    COPY_NEXT_PAGE, COPY_PREV_PAGE, COPY_SCORE_PLACEHOLDER_TITLE, COPY_SYSTEM_LABEL,
    COPY_TOGGLE_MARGINS, COPY_TOGGLE_MEASURES, COPY_VIEW_TITLE, COPY_ZOOM_100, COPY_ZOOM_150,
    COPY_ZOOM_FIT_PAGE, COPY_ZOOM_FIT_WIDTH, UI_COPY_CATALOG, format_active_measure_zh,
    format_budget_status_zh, format_measure_number_zh, format_page_indicator_zh,
    format_system_label_zh,
};
use views::score_page_preview_ui::{
    DEFAULT_BINDING_GUTTER_MM, DEFAULT_MARGIN_BOTTOM_MM, DEFAULT_MARGIN_LEFT_MM,
    DEFAULT_MARGIN_RIGHT_MM, DEFAULT_MARGIN_TOP_MM, DEFAULT_PAGE_HEIGHT_MM, DEFAULT_PAGE_WIDTH_MM,
    MAX_PREVIEW_DRAW2D_PRIMITIVES, MEASURES_PER_SYSTEM_DEFAULT, PreviewZoomMode,
    SYSTEMS_PER_PAGE_DEFAULT, ScorePagePreviewAction, ScorePagePreviewColors,
    ScorePagePreviewLayout, ScorePagePreviewState, apply_preview_action,
    build_score_page_preview_frame, handle_preview_pointer_down, render_score_page_preview,
};

fn standard_viewport() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 800.0)
}

fn contains_text(commands: &[Draw2dCommand], needle: &str) -> bool {
    commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

fn has_cjk_char(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn collect_draw_colors(commands: &[Draw2dCommand]) -> Vec<Draw2dColor> {
    let mut colors = Vec::new();
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                colors.push(*fill);
                colors.push(*stroke);
            }
            Draw2dCommand::Line { color, .. } => {
                colors.push(*color);
            }
            _ => {}
        }
    }
    colors
}

#[test]
fn all_four_themes_have_distinct_palettes_and_rendered_frames() {
    let state = ScorePagePreviewState::default_demo();
    let vp = standard_viewport();
    let themes = DawThemeId::ALL;
    assert_eq!(themes.len(), 4);

    let mut palettes = Vec::with_capacity(themes.len());
    let mut command_sets = Vec::with_capacity(themes.len());
    let mut color_streams = Vec::with_capacity(themes.len());

    for theme_id in themes {
        let palette = ScorePagePreviewColors::for_theme(theme_id);
        assert_eq!(palette.theme_id, theme_id);

        let frame = build_score_page_preview_frame(&state, vp, theme_id);
        assert_eq!(frame.theme_id, theme_id);
        assert!(frame.budget.within_budget);
        assert!(frame.budget.primitives_emitted > 0);
        assert!(frame.budget.primitives_emitted <= MAX_PREVIEW_DRAW2D_PRIMITIVES);
        assert_eq!(frame.commands.len(), frame.budget.primitives_emitted);

        palettes.push(palette);
        color_streams.push(collect_draw_colors(&frame.commands));
        command_sets.push(frame.commands);
    }

    for i in 0..themes.len() {
        for j in (i + 1)..themes.len() {
            assert_ne!(palettes[i], palettes[j]);
            assert_ne!(palettes[i].canvas_bg, palettes[j].canvas_bg);
            assert_ne!(command_sets[i], command_sets[j]);
            assert_ne!(color_streams[i], color_streams[j]);
        }
    }
}

#[test]
fn primitive_budget_holds_across_themes_zoom_modes_and_viewports() {
    let viewports = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(0.0, 0.0, 120.0, 90.0),
        Rect::new(0.0, 0.0, 640.0, 480.0),
        standard_viewport(),
        Rect::new(0.0, 0.0, 3840.0, 2160.0),
    ];

    assert_eq!(MAX_PREVIEW_DRAW2D_PRIMITIVES, 1150);

    for theme_id in DawThemeId::ALL {
        for zoom_mode in PreviewZoomMode::ALL {
            for vp in viewports {
                let mut state = ScorePagePreviewState::default_demo();
                state.zoom_mode = zoom_mode;
                let frame = build_score_page_preview_frame(&state, vp, theme_id);
                assert!(frame.budget.within_budget);
                assert!(frame.budget.primitives_emitted > 0);
                assert!(frame.budget.primitives_emitted <= 1150);
                assert_eq!(frame.commands.len(), frame.budget.primitives_emitted);
                assert!(contains_text(&frame.commands, COPY_BUDGET_NORMAL));
                assert!(contains_text(&frame.commands, "/1150"));
            }
        }
    }
}

#[test]
fn render_appends_to_existing_command_buffer_and_reports_delta() {
    let state = ScorePagePreviewState::default_demo();
    let vp = standard_viewport();
    let mut commands = Vec::new();

    let first = render_score_page_preview(&state, vp, DawThemeId::Dark, &mut commands);
    assert!(first.within_budget);
    assert_eq!(commands.len(), first.primitives_emitted);

    let second = render_score_page_preview(&state, vp, DawThemeId::Light, &mut commands);
    assert!(second.within_budget);
    assert_eq!(second.primitives_emitted, first.primitives_emitted);
    assert_eq!(commands.len(), first.primitives_emitted + second.primitives_emitted);
}

#[test]
fn empty_state_renders_empty_notice_and_transparent_token_none() {
    let state = ScorePagePreviewState::empty();
    let vp = standard_viewport();
    let frame = build_score_page_preview_frame(&state, vp, DawThemeId::Dark);

    assert!(frame.budget.within_budget);
    assert!(frame.budget.primitives_emitted <= MAX_PREVIEW_DRAW2D_PRIMITIVES);
    assert!(contains_text(&frame.commands, COPY_EMPTY_PAGES));
    assert!(contains_text(&frame.commands, COPY_EMPTY_HINT));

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
fn toggles_and_active_measure_change_primitive_counts_within_budget() {
    let vp = standard_viewport();
    let mut state = ScorePagePreviewState::default_demo();
    state.set_active_measure(Some(1));
    let full = build_score_page_preview_frame(&state, vp, DawThemeId::WarmAnalog);

    state.toggle_margin_guides();
    assert!(!state.show_margin_guides);
    let no_guides = build_score_page_preview_frame(&state, vp, DawThemeId::WarmAnalog);
    assert!(full.budget.primitives_emitted > no_guides.budget.primitives_emitted);

    state.toggle_measure_numbers();
    assert!(!state.show_measure_numbers);
    let no_guides_or_numbers =
        build_score_page_preview_frame(&state, vp, DawThemeId::WarmAnalog);
    assert!(no_guides.budget.primitives_emitted > no_guides_or_numbers.budget.primitives_emitted);

    state.set_active_measure(None);
    let bare = build_score_page_preview_frame(&state, vp, DawThemeId::HighContrast);
    assert!(no_guides_or_numbers.budget.primitives_emitted > bare.budget.primitives_emitted);
    assert!(bare.budget.within_budget);
    assert!(bare.budget.primitives_emitted <= MAX_PREVIEW_DRAW2D_PRIMITIVES);

    let mut off_page = ScorePagePreviewState::new(4);
    off_page.set_active_measure(Some(25));
    let off_frame = build_score_page_preview_frame(&off_page, vp, DawThemeId::Dark);
    assert!(contains_text(&off_frame.commands, COPY_AUDITION_ACTIVE));
    assert!(contains_text(&off_frame.commands, "第 25 小节"));
}

#[test]
fn page_navigation_boundaries_for_empty_single_and_multi_page_states() {
    let mut empty = ScorePagePreviewState::empty();
    assert!(!empty.has_pages());
    assert_eq!(empty.current_page, 0);
    assert_eq!(empty.current_page_one_based(), 0);
    assert_eq!(empty.first_measure_on_current_page(), 0);
    assert_eq!(empty.last_measure_on_current_page(), 0);
    assert!(!empty.prev_page());
    assert!(!empty.next_page());
    assert!(!empty.go_to_page(0));
    assert!(!empty.go_to_page(5));

    let mut single = ScorePagePreviewState::new(1);
    assert!(single.has_pages());
    assert_eq!(single.current_page_one_based(), 1);
    assert!(!single.prev_page());
    assert!(!single.next_page());
    assert!(!single.go_to_page(0));
    assert!(!single.go_to_page(99));
    let per_page = (SYSTEMS_PER_PAGE_DEFAULT * MEASURES_PER_SYSTEM_DEFAULT) as u32;
    assert_eq!(single.measures_per_page(), per_page);
    assert_eq!(single.first_measure_on_current_page(), 1);
    assert_eq!(single.last_measure_on_current_page(), per_page);

    let mut multi = ScorePagePreviewState::new(4);
    assert!(multi.next_page());
    assert_eq!(multi.current_page, 1);
    assert_eq!(multi.first_measure_on_current_page(), per_page + 1);
    assert_eq!(multi.last_measure_on_current_page(), per_page * 2);
    assert!(multi.go_to_page(usize::MAX));
    assert_eq!(multi.current_page, 3);
    assert_eq!(multi.current_page_one_based(), 4);
    assert!(!multi.next_page());
    assert!(!multi.go_to_page(usize::MAX));

    multi.set_total_pages(2);
    assert_eq!(multi.current_page, 1);
    assert_eq!(multi.current_page_one_based(), 2);

    multi.set_total_pages(0);
    assert_eq!(multi.current_page, 0);
    assert_eq!(multi.current_page_one_based(), 0);
}

#[test]
fn zoom_mode_bounds_multipliers_and_layout_scaling() {
    let mut mode = PreviewZoomMode::FitPage;
    assert_eq!(mode.fixed_multiplier(), None);
    assert_eq!(mode.zoom_out(), PreviewZoomMode::FitPage);

    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::FitWidth);
    assert_eq!(mode.fixed_multiplier(), None);
    assert_eq!(mode.zoom_out(), PreviewZoomMode::FitPage);

    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::Percent100);
    assert_eq!(mode.fixed_multiplier(), Some(1.0));
    assert_eq!(mode.zoom_out(), PreviewZoomMode::FitWidth);

    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::Percent150);
    assert_eq!(mode.fixed_multiplier(), Some(1.5));
    assert_eq!(mode.zoom_in(), PreviewZoomMode::Percent150);
    assert_eq!(mode.zoom_out(), PreviewZoomMode::Percent100);

    mode = mode.cycle_next();
    assert_eq!(mode, PreviewZoomMode::FitPage);

    assert_eq!(PreviewZoomMode::FitPage.zoom_in(), PreviewZoomMode::FitWidth);
    assert_eq!(
        PreviewZoomMode::FitWidth.zoom_in(),
        PreviewZoomMode::Percent100
    );
    assert_eq!(
        PreviewZoomMode::Percent100.zoom_in(),
        PreviewZoomMode::Percent150
    );

    let vp = standard_viewport();
    let mut state = ScorePagePreviewState::default_demo();
    state.set_zoom_mode(PreviewZoomMode::Percent100);
    let layout_100 = ScorePagePreviewLayout::compute(vp, &state);
    state.set_zoom_mode(PreviewZoomMode::Percent150);
    let layout_150 = ScorePagePreviewLayout::compute(vp, &state);

    assert!((layout_150.pixels_per_mm - layout_100.pixels_per_mm * 1.5).abs() < 1e-4);
    assert!((layout_100.page_rect.size.x - DEFAULT_PAGE_WIDTH_MM * layout_100.pixels_per_mm).abs() < 1e-3);
    assert!((layout_100.page_rect.size.y - DEFAULT_PAGE_HEIGHT_MM * layout_100.pixels_per_mm).abs() < 1e-3);
    assert!(
        (layout_100.gutter_rect.size.x - DEFAULT_BINDING_GUTTER_MM * layout_100.pixels_per_mm)
            .abs()
            < 1e-3
    );
    let inset_left = (DEFAULT_MARGIN_LEFT_MM + DEFAULT_BINDING_GUTTER_MM) * layout_100.pixels_per_mm;
    let inset_right = DEFAULT_MARGIN_RIGHT_MM * layout_100.pixels_per_mm;
    let inset_top = DEFAULT_MARGIN_TOP_MM * layout_100.pixels_per_mm;
    let inset_bottom = DEFAULT_MARGIN_BOTTOM_MM * layout_100.pixels_per_mm;
    assert!((layout_100.printable_rect.origin.x - (layout_100.page_rect.origin.x + inset_left)).abs() < 1e-3);
    assert!((layout_100.printable_rect.origin.y - (layout_100.page_rect.origin.y + inset_top)).abs() < 1e-3);
    assert!(
        (layout_100.printable_rect.size.x
            - (layout_100.page_rect.size.x - inset_left - inset_right))
            .abs()
            < 1e-3
    );
    assert!(
        (layout_100.printable_rect.size.y
            - (layout_100.page_rect.size.y - inset_top - inset_bottom))
            .abs()
            < 1e-3
    );
}

#[test]
fn pointer_hit_testing_and_actions_cover_buttons_and_invalid_coords() {
    let mut state = ScorePagePreviewState::new(3);
    let vp = standard_viewport();
    let layout = ScorePagePreviewLayout::compute(vp, &state);

    assert_eq!(
        handle_preview_pointer_down(&mut state, vp, f32::NAN, 10.0),
        None
    );
    assert_eq!(
        handle_preview_pointer_down(&mut state, vp, f32::INFINITY, 10.0),
        None
    );
    assert_eq!(handle_preview_pointer_down(&mut state, vp, -5.0, -5.0), None);

    assert_eq!(
        handle_preview_pointer_down(
            &mut state,
            vp,
            layout.next_button_rect.origin.x + 8.0,
            layout.next_button_rect.origin.y + 8.0,
        ),
        Some(ScorePagePreviewAction::NextPage)
    );
    assert_eq!(state.current_page, 1);

    assert_eq!(
        handle_preview_pointer_down(
            &mut state,
            vp,
            layout.prev_button_rect.origin.x + 8.0,
            layout.prev_button_rect.origin.y + 8.0,
        ),
        Some(ScorePagePreviewAction::PrevPage)
    );
    assert_eq!(state.current_page, 0);

    assert_eq!(
        handle_preview_pointer_down(
            &mut state,
            vp,
            layout.zoom_button_rect.origin.x + 8.0,
            layout.zoom_button_rect.origin.y + 8.0,
        ),
        Some(ScorePagePreviewAction::CycleZoom)
    );
    assert_eq!(state.zoom_mode, PreviewZoomMode::FitWidth);

    assert_eq!(
        handle_preview_pointer_down(
            &mut state,
            vp,
            layout.margins_button_rect.origin.x + 8.0,
            layout.margins_button_rect.origin.y + 8.0,
        ),
        Some(ScorePagePreviewAction::ToggleMarginGuides)
    );
    assert!(!state.show_margin_guides);

    assert_eq!(
        handle_preview_pointer_down(
            &mut state,
            vp,
            layout.measures_button_rect.origin.x + 8.0,
            layout.measures_button_rect.origin.y + 8.0,
        ),
        Some(ScorePagePreviewAction::ToggleMeasureNumbers)
    );
    assert!(!state.show_measure_numbers);

    assert!(apply_preview_action(
        &mut state,
        ScorePagePreviewAction::GoToPage(50),
    ));
    assert_eq!(state.current_page, 2);
    assert!(!apply_preview_action(
        &mut state,
        ScorePagePreviewAction::GoToPage(50),
    ));
    assert!(apply_preview_action(
        &mut state,
        ScorePagePreviewAction::SetZoom(PreviewZoomMode::Percent150),
    ));
    assert!(!apply_preview_action(
        &mut state,
        ScorePagePreviewAction::SetZoom(PreviewZoomMode::Percent150),
    ));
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

#[test]
fn ui_copy_catalog_and_formatters_are_simplified_chinese_and_unique() {
    let required = [
        COPY_VIEW_TITLE,
        COPY_HEADER_SUBTITLE,
        COPY_PREV_PAGE,
        COPY_NEXT_PAGE,
        COPY_ZOOM_FIT_PAGE,
        COPY_ZOOM_FIT_WIDTH,
        COPY_ZOOM_100,
        COPY_ZOOM_150,
        COPY_TOGGLE_MARGINS,
        COPY_TOGGLE_MEASURES,
        COPY_AUDITION_ACTIVE,
        COPY_EMPTY_PAGES,
        COPY_BINDING_GUTTER,
        COPY_MARGIN_GUIDE,
        COPY_SYSTEM_LABEL,
        COPY_FOOTER_HINT,
        COPY_SCORE_PLACEHOLDER_TITLE,
        COPY_EMPTY_HINT,
        COPY_BUDGET_NORMAL,
        COPY_BUDGET_CLAMPED,
    ];

    assert_eq!(UI_COPY_CATALOG.len(), required.len());
    for phrase in required {
        assert!(UI_COPY_CATALOG.contains(&phrase));
    }

    for (i, entry) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk_char(entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        for other in &UI_COPY_CATALOG[(i + 1)..] {
            assert_ne!(entry, other);
        }
    }

    for mode in PreviewZoomMode::ALL {
        assert!(UI_COPY_CATALOG.contains(&mode.label()));
    }

    assert_eq!(format_page_indicator_zh(0, 0), COPY_EMPTY_PAGES);
    assert_eq!(format_page_indicator_zh(0, 4), "第 1/4 页");
    assert_eq!(format_page_indicator_zh(99, 4), "第 4/4 页");
    assert_eq!(format_active_measure_zh(0), "正在试听 · 第 1 小节");
    assert_eq!(format_active_measure_zh(12), "正在试听 · 第 12 小节");
    assert_eq!(format_measure_number_zh(0), "1");
    assert_eq!(format_measure_number_zh(8), "8");
    assert_eq!(format_system_label_zh(0), "谱表行 1");
    assert_eq!(format_system_label_zh(3), "谱表行 3");
    assert_eq!(format_budget_status_zh(120, 1150, true), "图元预算正常 120/1150");
    assert_eq!(
        format_budget_status_zh(1200, 1150, false),
        "图元预算已截断 1200/1150"
    );
}
