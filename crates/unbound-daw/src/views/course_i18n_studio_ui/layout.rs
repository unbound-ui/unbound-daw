use unbound_ui::math::{Rect, Vec2};

use crate::views::course_i18n_studio_ui::state::{
    CourseI18nStudioAction, CourseI18nStudioState, LocaleTag, MAX_VISIBLE_ROWS, StudioTab,
    TermDomain,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CourseI18nStudioLayout {
    pub viewport: Rect,
    pub root_panel: Rect,
    pub header_rect: Rect,
    pub tab_course_rect: Rect,
    pub tab_term_rect: Rect,
    pub score_badge_rect: Rect,
    pub summary_bar_rect: Rect,
    pub filter_bar_rect: Rect,
    pub list_body_rect: Rect,
    pub sidebar_rect: Rect,
    pub bottom_panel_rect: Rect,
    pub hint_toggle_rect: Rect,
    pub locale_rects: [Rect; 5],
    pub domain_all_rect: Rect,
    pub domain_rects: [Rect; 8],
    pub lesson_rects: Vec<Rect>,
    pub row_rects: Vec<Rect>,
}

fn sanitize_viewport(viewport_size: Vec2) -> (f32, f32) {
    let vw = if viewport_size.x.is_finite() && viewport_size.x > 0.0 {
        viewport_size.x.max(640.0)
    } else {
        1280.0
    };
    let vh = if viewport_size.y.is_finite() && viewport_size.y > 0.0 {
        viewport_size.y.max(420.0)
    } else {
        720.0
    };
    (vw, vh)
}

#[must_use]
pub fn clamp_rect(rect: Rect, bounds: Rect) -> Rect {
    let x = rect
        .origin
        .x
        .clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let y = rect
        .origin
        .y
        .clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - x).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - y).max(0.0);
    Rect::new(
        x,
        y,
        rect.size.x.clamp(0.0, max_w),
        rect.size.y.clamp(0.0, max_h),
    )
}

#[must_use]
pub fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_course_i18n_studio_layout(
    state: &CourseI18nStudioState,
    viewport_size: Vec2,
) -> CourseI18nStudioLayout {
    let (vw, vh) = sanitize_viewport(viewport_size);
    let viewport = Rect::new(0.0, 0.0, vw, vh);
    let outer_pad = 16.0_f32;
    let root_panel = clamp_rect(
        Rect::new(
            outer_pad,
            outer_pad,
            (vw - outer_pad * 2.0).max(0.0),
            (vh - outer_pad * 2.0).max(0.0),
        ),
        viewport,
    );

    let pad = 14.0_f32;
    let inner_x = root_panel.origin.x + pad;
    let inner_w = (root_panel.size.x - pad * 2.0).max(0.0);

    let header_rect = clamp_rect(
        Rect::new(inner_x, root_panel.origin.y + pad, inner_w, 48.0),
        root_panel,
    );

    let tab_w = 132.0_f32.min((inner_w * 0.2).max(96.0));
    let tab_h = 34.0_f32;
    let tab_y = header_rect.origin.y + 7.0;
    let tab_course_rect = clamp_rect(
        Rect::new(header_rect.origin.x + 240.0, tab_y, tab_w, tab_h),
        header_rect,
    );
    let tab_term_rect = clamp_rect(
        Rect::new(
            tab_course_rect.origin.x + tab_course_rect.size.x + 8.0,
            tab_y,
            tab_w,
            tab_h,
        ),
        header_rect,
    );

    let badge_w = 156.0_f32.min((inner_w * 0.22).max(100.0));
    let score_badge_rect = clamp_rect(
        Rect::new(
            header_rect.origin.x + header_rect.size.x - badge_w,
            tab_y,
            badge_w,
            tab_h,
        ),
        header_rect,
    );

    let summary_bar_rect = clamp_rect(
        Rect::new(
            inner_x,
            header_rect.origin.y + header_rect.size.y + 10.0,
            inner_w,
            42.0,
        ),
        root_panel,
    );

    let filter_bar_rect = clamp_rect(
        Rect::new(
            inner_x,
            summary_bar_rect.origin.y + summary_bar_rect.size.y + 8.0,
            inner_w,
            34.0,
        ),
        root_panel,
    );

    let bottom_h = if state.active_tab == StudioTab::Course && state.hint_expanded {
        118.0
    } else {
        84.0
    };
    let bottom_y = (root_panel.origin.y + root_panel.size.y - pad - bottom_h)
        .max(filter_bar_rect.origin.y + filter_bar_rect.size.y + 12.0);
    let bottom_panel_rect = clamp_rect(Rect::new(inner_x, bottom_y, inner_w, bottom_h), root_panel);

    let body_top = filter_bar_rect.origin.y + filter_bar_rect.size.y + 10.0;
    let body_h = (bottom_panel_rect.origin.y - body_top - 10.0).max(120.0);

    let sidebar_w = if state.active_tab == StudioTab::Course {
        (inner_w * 0.24).clamp(210.0, 320.0)
    } else {
        0.0
    };
    let sidebar_rect = clamp_rect(Rect::new(inner_x, body_top, sidebar_w, body_h), root_panel);

    let list_x = if sidebar_w > 0.0 {
        sidebar_rect.origin.x + sidebar_rect.size.x + 12.0
    } else {
        inner_x
    };
    let list_w = (inner_x + inner_w - list_x).max(0.0);
    let list_body_rect = clamp_rect(Rect::new(list_x, body_top, list_w, body_h), root_panel);

    let hint_toggle_rect = clamp_rect(
        Rect::new(
            bottom_panel_rect.origin.x + bottom_panel_rect.size.x - 116.0,
            bottom_panel_rect.origin.y + 8.0,
            104.0,
            26.0,
        ),
        bottom_panel_rect,
    );

    let mut locale_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
    let loc_gap = 6.0_f32;
    let loc_w = 88.0_f32.min((summary_bar_rect.size.x * 0.1).max(60.0));
    let loc_start_x =
        summary_bar_rect.origin.x + summary_bar_rect.size.x - (loc_w * 5.0 + loc_gap * 4.0) - 8.0;
    for (idx, rect_slot) in locale_rects.iter_mut().enumerate() {
        *rect_slot = clamp_rect(
            Rect::new(
                loc_start_x + idx as f32 * (loc_w + loc_gap),
                summary_bar_rect.origin.y + 7.0,
                loc_w,
                28.0,
            ),
            summary_bar_rect,
        );
    }

    let dom_count = 9.0_f32;
    let dom_gap = 6.0_f32;
    let dom_w = ((filter_bar_rect.size.x - dom_gap * (dom_count - 1.0)) / dom_count).max(40.0);
    let domain_all_rect = clamp_rect(
        Rect::new(
            filter_bar_rect.origin.x,
            filter_bar_rect.origin.y + 3.0,
            dom_w,
            28.0,
        ),
        filter_bar_rect,
    );
    let mut domain_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 8];
    for (idx, slot) in domain_rects.iter_mut().enumerate() {
        *slot = clamp_rect(
            Rect::new(
                filter_bar_rect.origin.x + (idx + 1) as f32 * (dom_w + dom_gap),
                filter_bar_rect.origin.y + 3.0,
                dom_w,
                28.0,
            ),
            filter_bar_rect,
        );
    }

    let mut lesson_rects = Vec::new();
    if sidebar_w > 0.0 {
        let count = state.lessons.len().min(MAX_VISIBLE_ROWS);
        let row_h = 46.0_f32;
        let gap = 6.0_f32;
        for idx in 0..count {
            let y = sidebar_rect.origin.y + 32.0 + idx as f32 * (row_h + gap);
            if y + row_h > sidebar_rect.origin.y + sidebar_rect.size.y {
                break;
            }
            lesson_rects.push(clamp_rect(
                Rect::new(
                    sidebar_rect.origin.x + 8.0,
                    y,
                    (sidebar_rect.size.x - 16.0).max(0.0),
                    row_h,
                ),
                sidebar_rect,
            ));
        }
    }

    let mut row_rects = Vec::new();
    let row_start_y = list_body_rect.origin.y + 34.0;
    let avail_h = (list_body_rect.origin.y + list_body_rect.size.y - row_start_y - 6.0).max(0.0);
    let row_h = 34.0_f32;
    let row_gap = 4.0_f32;
    let total_rows = match state.active_tab {
        StudioTab::Course => state.active_lesson().map_or(0, |lesson| {
            lesson
                .assertions
                .len()
                .saturating_sub(state.course_scroll_offset)
        }),
        StudioTab::Terminology => state
            .filtered_term_indices()
            .len()
            .saturating_sub(state.term_scroll_offset),
    };
    let visible_cap = total_rows.min(MAX_VISIBLE_ROWS);
    for idx in 0..visible_cap {
        let y = row_start_y + idx as f32 * (row_h + row_gap);
        if y + row_h > row_start_y + avail_h + 0.5 {
            break;
        }
        row_rects.push(clamp_rect(
            Rect::new(
                list_body_rect.origin.x + 8.0,
                y,
                (list_body_rect.size.x - 16.0).max(0.0),
                row_h,
            ),
            list_body_rect,
        ));
    }

    CourseI18nStudioLayout {
        viewport,
        root_panel,
        header_rect,
        tab_course_rect,
        tab_term_rect,
        score_badge_rect,
        summary_bar_rect,
        filter_bar_rect,
        list_body_rect,
        sidebar_rect,
        bottom_panel_rect,
        hint_toggle_rect,
        locale_rects,
        domain_all_rect,
        domain_rects,
        lesson_rects,
        row_rects,
    }
}

#[must_use]
pub fn hit_test_course_i18n_studio_layout(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    point: Vec2,
) -> CourseI18nStudioAction {
    if point_in_rect(point, layout.tab_course_rect) {
        return CourseI18nStudioAction::SwitchTab(StudioTab::Course);
    }
    if point_in_rect(point, layout.tab_term_rect) {
        return CourseI18nStudioAction::SwitchTab(StudioTab::Terminology);
    }

    match state.active_tab {
        StudioTab::Course => {
            if point_in_rect(point, layout.hint_toggle_rect) {
                return CourseI18nStudioAction::ToggleHint;
            }
            for (idx, rect) in layout.lesson_rects.iter().enumerate() {
                if point_in_rect(point, *rect) {
                    return CourseI18nStudioAction::SelectLesson(idx);
                }
            }
            for (idx, rect) in layout.row_rects.iter().enumerate() {
                if point_in_rect(point, *rect) {
                    return CourseI18nStudioAction::ToggleAssertion(
                        state.course_scroll_offset + idx,
                    );
                }
            }
        }
        StudioTab::Terminology => {
            for (idx, rect) in layout.locale_rects.iter().enumerate() {
                if point_in_rect(point, *rect)
                    && let Some(locale) = LocaleTag::ALL.get(idx).copied()
                {
                    return CourseI18nStudioAction::SwitchLocale(locale);
                }
            }
            if point_in_rect(point, layout.domain_all_rect) {
                return CourseI18nStudioAction::FilterDomain(None);
            }
            for (idx, rect) in layout.domain_rects.iter().enumerate() {
                if point_in_rect(point, *rect)
                    && let Some(domain) = TermDomain::ALL.get(idx).copied()
                {
                    return CourseI18nStudioAction::FilterDomain(Some(domain));
                }
            }
            let filtered = state.filtered_term_indices();
            for (idx, rect) in layout.row_rects.iter().enumerate() {
                if point_in_rect(point, *rect)
                    && let Some(term_idx) = filtered.get(state.term_scroll_offset + idx).copied()
                {
                    return CourseI18nStudioAction::SelectTerm(term_idx);
                }
            }
        }
    }

    CourseI18nStudioAction::None
}
