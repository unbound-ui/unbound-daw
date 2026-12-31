use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::course_i18n_studio_ui::copy::{
    COPY_COURSE_ASSERTIONS_HEADER, COPY_COURSE_HINT_COLLAPSE, COPY_COURSE_HINT_EXPAND,
    COPY_COURSE_LESSON_LIST_TITLE, COPY_COURSE_PROGRESS_TITLE, COPY_COURSE_STEP_INSTRUCTION_LABEL,
    COPY_STUDIO_SUBTITLE, COPY_STUDIO_TITLE, COPY_TERM_COL_DOMAIN, COPY_TERM_COL_ISSUE,
    COPY_TERM_COL_KEY, COPY_TERM_COL_SOURCE, COPY_TERM_COL_TARGET, COPY_TERM_DOMAIN_ALL,
    COPY_TERM_MISSING_PLACEHOLDER, COPY_TERM_PREVIEW_EMPTY, COPY_TERM_PREVIEW_HEADER,
    assertion_status_label_zh, domain_label_zh, format_coverage_pct_zh, format_issue_summary_zh,
    format_score_badge_zh, format_step_progress_zh, issue_label_zh, locale_label_zh, tab_label_zh,
};
use crate::views::course_i18n_studio_ui::layout::{
    CourseI18nStudioLayout, clamp_rect, compute_course_i18n_studio_layout,
    hit_test_course_i18n_studio_layout,
};
use crate::views::course_i18n_studio_ui::state::{
    AssertionStatus, COURSE_I18N_STUDIO_MAX_PRIMITIVES, CourseI18nStudioAction,
    CourseI18nStudioState, LocaleTag, StudioTab, TermDomain, TermIssueKind,
};
use crate::views::course_i18n_studio_ui::theme_bridge::CourseI18nStudioColors;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourseI18nRenderStats {
    pub frame_primitives: usize,
    pub bar_primitives: usize,
    pub row_primitives: usize,
    pub bottom_panel_primitives: usize,
    pub visible_rows: usize,
    pub highlighted_issue_rows: usize,
    pub total_primitives: usize,
}

fn rounded_box(
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    }
}

fn render_header_and_tabs(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    colors: &CourseI18nStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(rounded_box(
        layout.viewport,
        0.0,
        CourseI18nStudioColors::draw2d(colors.backdrop_base),
        CourseI18nStudioColors::draw2d(colors.backdrop_base),
        0.0,
    ));
    cmds.push(rounded_box(
        layout.root_panel,
        12.0,
        CourseI18nStudioColors::draw2d(colors.panel_bg),
        CourseI18nStudioColors::draw2d(colors.border_strong),
        1.0,
    ));
    cmds.push(rounded_box(
        layout.header_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));

    let title_rect = clamp_rect(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 6.0,
            218.0,
            20.0,
        ),
        layout.header_rect,
    );
    cmds.push(Draw2dCommand::text(
        title_rect,
        COPY_STUDIO_TITLE,
        15.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));

    let subtitle_rect = clamp_rect(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 26.0,
            218.0,
            16.0,
        ),
        layout.header_rect,
    );
    cmds.push(Draw2dCommand::text(
        subtitle_rect,
        COPY_STUDIO_SUBTITLE,
        10.0,
        CourseI18nStudioColors::draw2d(colors.text_secondary),
    ));

    for (tab, rect) in [
        (StudioTab::Course, layout.tab_course_rect),
        (StudioTab::Terminology, layout.tab_term_rect),
    ] {
        let active = state.active_tab == tab;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_elevated_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let fg = if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(rounded_box(
            rect,
            6.0,
            CourseI18nStudioColors::draw2d(fill),
            CourseI18nStudioColors::draw2d(stroke),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 10.0,
                    rect.origin.y + 8.0,
                    (rect.size.x - 20.0).max(0.0),
                    18.0,
                ),
                rect,
            ),
            tab_label_zh(tab),
            12.0,
            CourseI18nStudioColors::draw2d(fg),
        ));
    }

    cmds.push(rounded_box(
        layout.score_badge_rect,
        6.0,
        CourseI18nStudioColors::draw2d(colors.accent_soft),
        CourseI18nStudioColors::draw2d(colors.selection_border),
        1.0,
    ));
    let badge_text = format_score_badge_zh(state.total_earned_points(), state.total_max_points());
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.score_badge_rect.origin.x + 8.0,
                layout.score_badge_rect.origin.y + 8.0,
                (layout.score_badge_rect.size.x - 16.0).max(0.0),
                18.0,
            ),
            layout.score_badge_rect,
        ),
        badge_text,
        11.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));
}

fn render_course_bars(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    colors: &CourseI18nStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(rounded_box(
        layout.summary_bar_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    let (passed, total) = state.active_lesson().map_or((0, 0), |lesson| {
        (lesson.passed_count(), lesson.assertions.len())
    });
    let progress_ratio = if total > 0 {
        (passed as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.summary_bar_rect.origin.x + 12.0,
                layout.summary_bar_rect.origin.y + 12.0,
                128.0,
                18.0,
            ),
            layout.summary_bar_rect,
        ),
        COPY_COURSE_PROGRESS_TITLE,
        12.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));

    let track_rect = clamp_rect(
        Rect::new(
            layout.summary_bar_rect.origin.x + 146.0,
            layout.summary_bar_rect.origin.y + 16.0,
            (layout.summary_bar_rect.size.x - 320.0).max(80.0),
            10.0,
        ),
        layout.summary_bar_rect,
    );
    cmds.push(rounded_box(
        track_rect,
        5.0,
        CourseI18nStudioColors::draw2d(colors.progress_track),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    if progress_ratio > 0.0 {
        let fill_rect = Rect::new(
            track_rect.origin.x,
            track_rect.origin.y,
            track_rect.size.x * progress_ratio,
            track_rect.size.y,
        );
        cmds.push(rounded_box(
            fill_rect,
            5.0,
            CourseI18nStudioColors::draw2d(colors.progress_fill),
            CourseI18nStudioColors::draw2d(colors.progress_fill),
            0.0,
        ));
    }

    let step_label = format_step_progress_zh(passed, total);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.summary_bar_rect.origin.x + layout.summary_bar_rect.size.x - 150.0,
                layout.summary_bar_rect.origin.y + 12.0,
                138.0,
                18.0,
            ),
            layout.summary_bar_rect,
        ),
        step_label,
        11.0,
        CourseI18nStudioColors::draw2d(colors.text_secondary),
    ));

    cmds.push(rounded_box(
        layout.filter_bar_rect,
        6.0,
        CourseI18nStudioColors::draw2d(colors.card_elevated_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    let instruction = state
        .active_lesson()
        .map_or("", |lesson| lesson.instruction_zh.as_str());
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.filter_bar_rect.origin.x + 12.0,
                layout.filter_bar_rect.origin.y + 8.0,
                (layout.filter_bar_rect.size.x - 24.0).max(0.0),
                18.0,
            ),
            layout.filter_bar_rect,
        ),
        format!("{COPY_COURSE_STEP_INSTRUCTION_LABEL}：{instruction}"),
        11.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));
}

fn render_term_bars(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    colors: &CourseI18nStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(rounded_box(
        layout.summary_bar_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));

    let cov_bps = state.coverage_bps(state.active_locale);
    let cov_text = format_coverage_pct_zh(cov_bps);
    let (missing, mismatch, forbidden) = state.issue_counts(state.active_locale);
    let issue_summary = format_issue_summary_zh(missing, mismatch, forbidden);

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.summary_bar_rect.origin.x + 12.0,
                layout.summary_bar_rect.origin.y + 6.0,
                220.0,
                16.0,
            ),
            layout.summary_bar_rect,
        ),
        cov_text,
        12.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.summary_bar_rect.origin.x + 12.0,
                layout.summary_bar_rect.origin.y + 23.0,
                280.0,
                14.0,
            ),
            layout.summary_bar_rect,
        ),
        issue_summary,
        10.0,
        CourseI18nStudioColors::draw2d(colors.text_secondary),
    ));

    let bar_track = clamp_rect(
        Rect::new(
            layout.summary_bar_rect.origin.x + 210.0,
            layout.summary_bar_rect.origin.y + 10.0,
            180.0_f32.min((layout.summary_bar_rect.size.x * 0.22).max(60.0)),
            8.0,
        ),
        layout.summary_bar_rect,
    );
    cmds.push(rounded_box(
        bar_track,
        4.0,
        CourseI18nStudioColors::draw2d(colors.progress_track),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    let ratio = (f32::from(cov_bps) / 10_000.0).clamp(0.0, 1.0);
    if ratio > 0.0 {
        cmds.push(rounded_box(
            Rect::new(
                bar_track.origin.x,
                bar_track.origin.y,
                bar_track.size.x * ratio,
                bar_track.size.y,
            ),
            4.0,
            CourseI18nStudioColors::draw2d(colors.status_success),
            CourseI18nStudioColors::draw2d(colors.status_success),
            0.0,
        ));
    }

    for (idx, rect) in layout.locale_rects.iter().enumerate() {
        let Some(locale) = LocaleTag::ALL.get(idx).copied() else {
            continue;
        };
        let active = state.active_locale == locale;
        cmds.push(rounded_box(
            *rect,
            5.0,
            CourseI18nStudioColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_elevated_bg
            }),
            CourseI18nStudioColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + 7.0,
                    (rect.size.x - 12.0).max(0.0),
                    14.0,
                ),
                *rect,
            ),
            locale_label_zh(locale),
            10.0,
            CourseI18nStudioColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    cmds.push(rounded_box(
        layout.filter_bar_rect,
        6.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    let all_active = state.active_domain.is_none();
    cmds.push(rounded_box(
        layout.domain_all_rect,
        5.0,
        CourseI18nStudioColors::draw2d(if all_active {
            colors.selection_fill
        } else {
            colors.card_elevated_bg
        }),
        CourseI18nStudioColors::draw2d(if all_active {
            colors.selection_border
        } else {
            colors.border_subtle
        }),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.domain_all_rect.origin.x + 6.0,
                layout.domain_all_rect.origin.y + 7.0,
                (layout.domain_all_rect.size.x - 12.0).max(0.0),
                14.0,
            ),
            layout.domain_all_rect,
        ),
        COPY_TERM_DOMAIN_ALL,
        10.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));

    for (idx, rect) in layout.domain_rects.iter().enumerate() {
        let Some(domain) = TermDomain::ALL.get(idx).copied() else {
            continue;
        };
        let active = state.active_domain == Some(domain);
        cmds.push(rounded_box(
            *rect,
            5.0,
            CourseI18nStudioColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_elevated_bg
            }),
            CourseI18nStudioColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + 7.0,
                    (rect.size.x - 12.0).max(0.0),
                    14.0,
                ),
                *rect,
            ),
            domain_label_zh(domain),
            10.0,
            CourseI18nStudioColors::draw2d(colors.text_primary),
        ));
    }
}

fn render_course_rows(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    colors: &CourseI18nStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    cmds.push(rounded_box(
        layout.sidebar_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.sidebar_rect.origin.x + 10.0,
                layout.sidebar_rect.origin.y + 8.0,
                (layout.sidebar_rect.size.x - 20.0).max(0.0),
                18.0,
            ),
            layout.sidebar_rect,
        ),
        COPY_COURSE_LESSON_LIST_TITLE,
        12.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));

    for (idx, rect) in layout.lesson_rects.iter().enumerate() {
        let Some(lesson) = state.lessons.get(idx) else {
            continue;
        };
        let active = idx == state.active_lesson_idx;
        cmds.push(rounded_box(
            *rect,
            6.0,
            CourseI18nStudioColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_elevated_bg
            }),
            CourseI18nStudioColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 8.0,
                    rect.origin.y + 6.0,
                    (rect.size.x - 16.0).max(0.0),
                    16.0,
                ),
                *rect,
            ),
            lesson.title_zh.as_str(),
            11.0,
            CourseI18nStudioColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 8.0,
                    rect.origin.y + 24.0,
                    (rect.size.x - 16.0).max(0.0),
                    14.0,
                ),
                *rect,
            ),
            format_step_progress_zh(lesson.passed_count(), lesson.assertions.len()),
            10.0,
            CourseI18nStudioColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(rounded_box(
        layout.list_body_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.list_body_rect.origin.x + 12.0,
                layout.list_body_rect.origin.y + 8.0,
                (layout.list_body_rect.size.x - 24.0).max(0.0),
                18.0,
            ),
            layout.list_body_rect,
        ),
        COPY_COURSE_ASSERTIONS_HEADER,
        12.0,
        CourseI18nStudioColors::draw2d(colors.text_primary),
    ));

    let mut visible = 0_usize;
    let mut issues = 0_usize;
    if let Some(lesson) = state.active_lesson() {
        for (idx, rect) in layout.row_rects.iter().enumerate() {
            let Some(assertion) = lesson.assertions.get(state.course_scroll_offset + idx) else {
                continue;
            };
            visible += 1;
            let (badge_bg, badge_fg, border_color) = match assertion.status {
                AssertionStatus::Passed => (
                    colors.status_success_soft,
                    colors.status_success,
                    colors.status_success,
                ),
                AssertionStatus::Failed => {
                    issues += 1;
                    (
                        colors.status_error_soft,
                        colors.status_error,
                        colors.status_error,
                    )
                }
                AssertionStatus::Pending => (
                    colors.status_warning_soft,
                    colors.status_warning,
                    colors.border_subtle,
                ),
            };
            cmds.push(rounded_box(
                *rect,
                6.0,
                CourseI18nStudioColors::draw2d(colors.card_elevated_bg),
                CourseI18nStudioColors::draw2d(border_color),
                1.0,
            ));
            let pill = clamp_rect(
                Rect::new(rect.origin.x + 8.0, rect.origin.y + 7.0, 62.0, 20.0),
                *rect,
            );
            cmds.push(rounded_box(
                pill,
                4.0,
                CourseI18nStudioColors::draw2d(badge_bg),
                CourseI18nStudioColors::draw2d(badge_fg),
                1.0,
            ));
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(pill.origin.x + 6.0, pill.origin.y + 3.0, 50.0, 14.0),
                    pill,
                ),
                assertion_status_label_zh(assertion.status),
                10.0,
                CourseI18nStudioColors::draw2d(badge_fg),
            ));
            let label_w = (rect.size.x * 0.48).max(120.0);
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(rect.origin.x + 80.0, rect.origin.y + 9.0, label_w, 16.0),
                    *rect,
                ),
                assertion.label_zh.as_str(),
                12.0,
                CourseI18nStudioColors::draw2d(colors.text_primary),
            ));
            let detail_x = rect.origin.x + 88.0 + label_w;
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        detail_x,
                        rect.origin.y + 9.0,
                        (rect.origin.x + rect.size.x - detail_x - 8.0).max(0.0),
                        16.0,
                    ),
                    *rect,
                ),
                assertion.detail_zh.as_str(),
                11.0,
                CourseI18nStudioColors::draw2d(colors.text_secondary),
            ));
        }
    }
    (visible, issues)
}

fn render_term_rows(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    colors: &CourseI18nStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    cmds.push(rounded_box(
        layout.list_body_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_subtle),
        1.0,
    ));

    let x0 = layout.list_body_rect.origin.x + 12.0;
    let total_w = (layout.list_body_rect.size.x - 24.0).max(100.0);
    let col_key_w = total_w * 0.22;
    let col_dom_w = total_w * 0.11;
    let col_src_w = total_w * 0.24;
    let col_tgt_w = total_w * 0.29;
    let col_iss_w = total_w * 0.14;
    let hy = layout.list_body_rect.origin.y + 9.0;

    for (ox, w, title) in [
        (0.0, col_key_w, COPY_TERM_COL_KEY),
        (col_key_w, col_dom_w, COPY_TERM_COL_DOMAIN),
        (col_key_w + col_dom_w, col_src_w, COPY_TERM_COL_SOURCE),
        (
            col_key_w + col_dom_w + col_src_w,
            col_tgt_w,
            COPY_TERM_COL_TARGET,
        ),
        (
            col_key_w + col_dom_w + col_src_w + col_tgt_w,
            col_iss_w,
            COPY_TERM_COL_ISSUE,
        ),
    ] {
        cmds.push(Draw2dCommand::text(
            clamp_rect(Rect::new(x0 + ox, hy, w, 16.0), layout.list_body_rect),
            title,
            10.0,
            CourseI18nStudioColors::draw2d(colors.text_secondary),
        ));
    }

    let filtered = state.filtered_term_indices();
    let mut visible = 0_usize;
    let mut issues = 0_usize;

    for (row_idx, rect) in layout.row_rects.iter().enumerate() {
        let Some(term_idx) = filtered.get(state.term_scroll_offset + row_idx).copied() else {
            continue;
        };
        let Some(entry) = state.terms.get(term_idx) else {
            continue;
        };
        visible += 1;
        let issue = entry.detect_issue(state.active_locale);
        let selected = term_idx == state.selected_term_idx;
        let (row_fill, row_stroke, badge_bg, badge_fg) = match issue {
            TermIssueKind::None => (
                if selected {
                    colors.selection_fill
                } else {
                    colors.card_elevated_bg
                },
                if selected {
                    colors.selection_border
                } else {
                    colors.border_subtle
                },
                colors.status_success_soft,
                colors.status_success,
            ),
            TermIssueKind::MissingKey => {
                issues += 1;
                (
                    colors.status_error_soft,
                    colors.status_error,
                    colors.status_error_soft,
                    colors.status_error,
                )
            }
            TermIssueKind::PlaceholderMismatch => {
                issues += 1;
                (
                    colors.status_warning_soft,
                    colors.status_warning,
                    colors.status_warning_soft,
                    colors.status_warning,
                )
            }
            TermIssueKind::ForbiddenVariant => {
                issues += 1;
                (
                    colors.highlight_diff_soft,
                    colors.highlight_diff,
                    colors.highlight_diff_soft,
                    colors.highlight_diff,
                )
            }
        };

        cmds.push(rounded_box(
            *rect,
            5.0,
            CourseI18nStudioColors::draw2d(row_fill),
            CourseI18nStudioColors::draw2d(row_stroke),
            1.0,
        ));
        let ry = rect.origin.y + 9.0;
        let rx = rect.origin.x + 6.0;
        let target_text = entry
            .translation_for(state.active_locale)
            .unwrap_or(COPY_TERM_MISSING_PLACEHOLDER);

        cmds.push(Draw2dCommand::text(
            clamp_rect(Rect::new(rx, ry, col_key_w - 6.0, 16.0), *rect),
            entry.key.as_str(),
            10.0,
            CourseI18nStudioColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(Rect::new(rx + col_key_w, ry, col_dom_w - 6.0, 16.0), *rect),
            domain_label_zh(entry.domain),
            10.0,
            CourseI18nStudioColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(rx + col_key_w + col_dom_w, ry, col_src_w - 6.0, 16.0),
                *rect,
            ),
            entry.source_zh.as_str(),
            11.0,
            CourseI18nStudioColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rx + col_key_w + col_dom_w + col_src_w,
                    ry,
                    col_tgt_w - 6.0,
                    16.0,
                ),
                *rect,
            ),
            target_text,
            11.0,
            CourseI18nStudioColors::draw2d(if issue == TermIssueKind::MissingKey {
                colors.status_error
            } else {
                colors.text_primary
            }),
        ));

        let pill = clamp_rect(
            Rect::new(
                rx + col_key_w + col_dom_w + col_src_w + col_tgt_w,
                rect.origin.y + 7.0,
                (col_iss_w - 14.0).max(48.0),
                20.0,
            ),
            *rect,
        );
        cmds.push(rounded_box(
            pill,
            4.0,
            CourseI18nStudioColors::draw2d(badge_bg),
            CourseI18nStudioColors::draw2d(badge_fg),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    pill.origin.x + 6.0,
                    pill.origin.y + 3.0,
                    (pill.size.x - 12.0).max(0.0),
                    14.0,
                ),
                pill,
            ),
            issue_label_zh(issue),
            10.0,
            CourseI18nStudioColors::draw2d(badge_fg),
        ));
    }

    (visible, issues)
}

fn render_bottom_panel(
    state: &CourseI18nStudioState,
    layout: &CourseI18nStudioLayout,
    colors: &CourseI18nStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(rounded_box(
        layout.bottom_panel_rect,
        8.0,
        CourseI18nStudioColors::draw2d(colors.card_bg),
        CourseI18nStudioColors::draw2d(colors.border_strong),
        1.0,
    ));

    match state.active_tab {
        StudioTab::Course => {
            let toggle_text = if state.hint_expanded {
                COPY_COURSE_HINT_COLLAPSE
            } else {
                COPY_COURSE_HINT_EXPAND
            };
            cmds.push(rounded_box(
                layout.hint_toggle_rect,
                5.0,
                CourseI18nStudioColors::draw2d(colors.accent_soft),
                CourseI18nStudioColors::draw2d(colors.selection_border),
                1.0,
            ));
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        layout.hint_toggle_rect.origin.x + 12.0,
                        layout.hint_toggle_rect.origin.y + 6.0,
                        (layout.hint_toggle_rect.size.x - 24.0).max(0.0),
                        14.0,
                    ),
                    layout.hint_toggle_rect,
                ),
                toggle_text,
                11.0,
                CourseI18nStudioColors::draw2d(colors.text_primary),
            ));

            let title = state
                .active_lesson()
                .map_or("", |lesson| lesson.title_zh.as_str());
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        layout.bottom_panel_rect.origin.x + 12.0,
                        layout.bottom_panel_rect.origin.y + 10.0,
                        (layout.bottom_panel_rect.size.x - 140.0).max(0.0),
                        18.0,
                    ),
                    layout.bottom_panel_rect,
                ),
                title,
                12.0,
                CourseI18nStudioColors::draw2d(colors.text_primary),
            ));

            if state.hint_expanded
                && let Some(lesson) = state.active_lesson()
            {
                cmds.push(Draw2dCommand::text(
                    clamp_rect(
                        Rect::new(
                            layout.bottom_panel_rect.origin.x + 12.0,
                            layout.bottom_panel_rect.origin.y + 42.0,
                            (layout.bottom_panel_rect.size.x - 24.0).max(0.0),
                            48.0,
                        ),
                        layout.bottom_panel_rect,
                    ),
                    lesson.hint_zh.as_str(),
                    11.0,
                    CourseI18nStudioColors::draw2d(colors.text_secondary),
                ));
            }
        }
        StudioTab::Terminology => {
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        layout.bottom_panel_rect.origin.x + 12.0,
                        layout.bottom_panel_rect.origin.y + 10.0,
                        220.0,
                        18.0,
                    ),
                    layout.bottom_panel_rect,
                ),
                COPY_TERM_PREVIEW_HEADER,
                12.0,
                CourseI18nStudioColors::draw2d(colors.text_primary),
            ));
            let rendered = state
                .interpolate_preview()
                .unwrap_or_else(|| COPY_TERM_PREVIEW_EMPTY.to_string());
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        layout.bottom_panel_rect.origin.x + 12.0,
                        layout.bottom_panel_rect.origin.y + 38.0,
                        (layout.bottom_panel_rect.size.x - 24.0).max(0.0),
                        24.0,
                    ),
                    layout.bottom_panel_rect,
                ),
                rendered,
                13.0,
                CourseI18nStudioColors::draw2d(colors.accent_primary),
            ));
        }
    }
}

#[must_use]
pub fn build_course_i18n_studio_commands(
    state: &CourseI18nStudioState,
    viewport_size: Vec2,
) -> Vec<Draw2dCommand> {
    build_course_i18n_studio_commands_with_stats(state, viewport_size).0
}

#[must_use]
pub fn build_course_i18n_studio_commands_with_stats(
    state: &CourseI18nStudioState,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, CourseI18nRenderStats) {
    let colors = CourseI18nStudioColors::for_theme(state.theme_id);
    let layout = compute_course_i18n_studio_layout(state, viewport_size);
    let mut cmds = Vec::with_capacity(256);

    render_header_and_tabs(state, &layout, &colors, &mut cmds);
    let frame_primitives = cmds.len();

    let bar_start = cmds.len();
    match state.active_tab {
        StudioTab::Course => render_course_bars(state, &layout, &colors, &mut cmds),
        StudioTab::Terminology => render_term_bars(state, &layout, &colors, &mut cmds),
    }
    let bar_primitives = cmds.len().saturating_sub(bar_start);

    let row_start = cmds.len();
    let (visible_rows, highlighted_issue_rows) = match state.active_tab {
        StudioTab::Course => render_course_rows(state, &layout, &colors, &mut cmds),
        StudioTab::Terminology => render_term_rows(state, &layout, &colors, &mut cmds),
    };
    let row_primitives = cmds.len().saturating_sub(row_start);

    let bottom_start = cmds.len();
    render_bottom_panel(state, &layout, &colors, &mut cmds);
    let bottom_panel_primitives = cmds.len().saturating_sub(bottom_start);

    if cmds.len() > COURSE_I18N_STUDIO_MAX_PRIMITIVES {
        cmds.truncate(COURSE_I18N_STUDIO_MAX_PRIMITIVES);
    }

    let stats = CourseI18nRenderStats {
        frame_primitives,
        bar_primitives,
        row_primitives,
        bottom_panel_primitives,
        visible_rows,
        highlighted_issue_rows,
        total_primitives: cmds.len(),
    };
    (cmds, stats)
}

#[must_use]
pub fn hit_test_course_i18n_studio(
    state: &CourseI18nStudioState,
    viewport_size: Vec2,
    point: Vec2,
) -> CourseI18nStudioAction {
    let layout = compute_course_i18n_studio_layout(state, viewport_size);
    hit_test_course_i18n_studio_layout(state, &layout, point)
}
