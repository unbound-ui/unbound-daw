use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::score_export_preflight_hud_ui::copy::{
    COPY_EXPORT_BLOCKED, COPY_EXPORT_READY, COPY_HIDE_EMPTY_OFF, COPY_HIDE_EMPTY_ON,
    COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_MODE_EXTRACTED_PART, COPY_MODE_FULL_SCORE,
    COPY_PAGE_EVEN, COPY_PAGE_ODD, COPY_SECTION_PAGE_WIREFRAME, COPY_SECTION_PART_HEADER,
    COPY_SECTION_PREFLIGHT, COPY_SECTION_SUMMARY, COPY_STATUS_BLOCKER, COPY_STATUS_PASS,
    COPY_STATUS_WARNING, format_gutter_label, format_page_badge, format_staff_space_label,
    format_summary_line, format_tempo_label, format_transpose_label,
};
use crate::views::score_export_preflight_hud_ui::state::{
    Draw2dContext, Draw2dRect, PreflightAuditSummary, PreflightSeverity,
    ScoreExportPreflightHudState,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::StudioThemeTokens;

#[must_use]
const fn token_none() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[must_use]
const fn color_of(c: Rgba8) -> Draw2dColor {
    c.to_draw2d()
}

#[must_use]
const fn severity_color(severity: PreflightSeverity, theme: &StudioThemeTokens) -> Rgba8 {
    match severity {
        PreflightSeverity::Pass => theme.status.success,
        PreflightSeverity::Warning => theme.status.warning,
        PreflightSeverity::Blocker => theme.status.error,
    }
}

#[must_use]
const fn severity_soft_color(severity: PreflightSeverity, theme: &StudioThemeTokens) -> Rgba8 {
    match severity {
        PreflightSeverity::Pass => theme.status.success_soft,
        PreflightSeverity::Warning => theme.status.warning_soft,
        PreflightSeverity::Blocker => theme.status.error_soft,
    }
}

#[must_use]
const fn severity_label(severity: PreflightSeverity) -> &'static str {
    match severity {
        PreflightSeverity::Pass => COPY_STATUS_PASS,
        PreflightSeverity::Warning => COPY_STATUS_WARNING,
        PreflightSeverity::Blocker => COPY_STATUS_BLOCKER,
    }
}

pub fn push_header_commands(
    state: &ScoreExportPreflightHudState,
    audit: &PreflightAuditSummary,
    rect: Draw2dRect,
    theme: &StudioThemeTokens,
    ctx: &mut Draw2dContext,
) -> usize {
    let start = ctx.len();
    let badge_w = 112.0;
    let badge_x = (rect.origin.x + rect.size.x - badge_w - 14.0).max(rect.origin.x + 260.0);

    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: color_of(theme.surface.panel),
        stroke: color_of(theme.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 320.0, 20.0),
        COPY_HUD_TITLE,
        14.0,
        color_of(theme.text.primary),
    ));

    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - badge_w - 180.0).max(160.0),
            16.0,
        ),
        COPY_HUD_SUBTITLE,
        10.0,
        color_of(theme.text.secondary),
    ));

    let format_rect = Rect::new(badge_x - 156.0, rect.origin.y + 15.0, 146.0, 28.0);
    ctx.push(Draw2dCommand::RoundedRect {
        rect: format_rect,
        radii: [6.0; 4],
        fill: color_of(theme.accent.soft),
        stroke: token_none(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            format_rect.origin.x + 8.0,
            format_rect.origin.y + 6.0,
            format_rect.size.x - 16.0,
            16.0,
        ),
        state.format.copy_label(),
        10.0,
        color_of(theme.accent.primary),
    ));

    let status_rect = Rect::new(badge_x, rect.origin.y + 15.0, badge_w, 28.0);
    ctx.push(Draw2dCommand::RoundedRect {
        rect: status_rect,
        radii: [6.0; 4],
        fill: color_of(severity_soft_color(audit.overall, theme)),
        stroke: color_of(severity_color(audit.overall, theme)),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            status_rect.origin.x + 10.0,
            status_rect.origin.y + 6.0,
            status_rect.size.x - 20.0,
            16.0,
        ),
        severity_label(audit.overall),
        11.0,
        color_of(severity_color(audit.overall, theme)),
    ));

    ctx.len().saturating_sub(start)
}

pub fn push_part_header_commands(
    state: &ScoreExportPreflightHudState,
    rect: Draw2dRect,
    theme: &StudioThemeTokens,
    ctx: &mut Draw2dContext,
) -> usize {
    let start = ctx.len();
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: color_of(theme.surface.card),
        stroke: color_of(theme.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 140.0, 16.0),
        COPY_SECTION_PART_HEADER,
        11.0,
        color_of(theme.text.secondary),
    ));

    let mode_text = if state.extracted_part_mode {
        COPY_MODE_EXTRACTED_PART
    } else {
        COPY_MODE_FULL_SCORE
    };
    let mode_rect = Rect::new(rect.origin.x + 116.0, rect.origin.y + 6.0, 76.0, 20.0);
    ctx.push(Draw2dCommand::RoundedRect {
        rect: mode_rect,
        radii: [4.0; 4],
        fill: color_of(theme.accent.selection_fill),
        stroke: color_of(theme.accent.selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            mode_rect.origin.x + 8.0,
            mode_rect.origin.y + 3.0,
            62.0,
            14.0,
        ),
        mode_text,
        10.0,
        color_of(theme.text.primary),
    ));

    let page_badge = format_page_badge(
        state.current_page,
        state.total_pages,
        state.preview_odd_page,
    );
    ctx.push(Draw2dCommand::text(
        Rect::new(
            (rect.origin.x + rect.size.x - 150.0).max(rect.origin.x + 210.0),
            rect.origin.y + 8.0,
            136.0,
            16.0,
        ),
        &page_badge,
        10.0,
        color_of(theme.text.secondary),
    ));

    let header_title = if let Some(part) = state.active_part() {
        if state.extracted_part_mode {
            format!("{} · {}", state.title, part.display_name)
        } else {
            format!("{} · {}", state.title, state.subtitle)
        }
    } else {
        state.title.clone()
    };

    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 28.0).max(200.0),
            20.0,
        ),
        &header_title,
        14.0,
        color_of(theme.text.primary),
    ));

    let detail_line = if let Some(part) = state.active_part() {
        format!(
            "作曲：{} · 编曲：{} · {} · {} · {}",
            state.composer,
            state.arranger,
            part.clef.copy_label(),
            format_transpose_label(part.transpose_semitones),
            format_tempo_label(state.tempo_bpm)
        )
    } else {
        format!(
            "作曲：{} · 编曲：{} · {}",
            state.composer,
            state.arranger,
            format_tempo_label(state.tempo_bpm)
        )
    };
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 56.0,
            (rect.size.x - 28.0).max(200.0),
            16.0,
        ),
        &detail_line,
        10.0,
        color_of(theme.text.secondary),
    ));

    ctx.len().saturating_sub(start)
}

pub fn push_checks_commands(
    audit: &PreflightAuditSummary,
    rect: Draw2dRect,
    theme: &StudioThemeTokens,
    ctx: &mut Draw2dContext,
) -> usize {
    let start = ctx.len();
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: color_of(theme.surface.panel),
        stroke: color_of(theme.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 200.0, 16.0),
        COPY_SECTION_PREFLIGHT,
        11.0,
        color_of(theme.text.primary),
    ));

    let row_start_y = rect.origin.y + 30.0;
    let avail_h = (rect.size.y - 40.0).max(40.0);
    let count = audit.items.len().max(1);
    let row_step = (avail_h / count as f32).clamp(20.0, 32.0);

    for (idx, item) in audit.items.iter().enumerate() {
        let row_y = row_start_y + idx as f32 * row_step;
        if row_y + row_step - 4.0 > rect.origin.y + rect.size.y - 6.0 {
            break;
        }
        let row_rect = Rect::new(
            rect.origin.x + 10.0,
            row_y,
            (rect.size.x - 20.0).max(120.0),
            (row_step - 4.0).max(16.0),
        );
        ctx.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: color_of(theme.surface.card),
            stroke: token_none(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let bar_rect = Rect::new(
            row_rect.origin.x + 4.0,
            row_rect.origin.y + 4.0,
            4.0,
            row_rect.size.y - 8.0,
        );
        ctx.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [2.0; 4],
            fill: color_of(severity_color(item.severity, theme)),
            stroke: token_none(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        ctx.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 14.0,
                row_rect.origin.y + 3.0,
                148.0,
                16.0,
            ),
            item.title,
            10.0,
            color_of(theme.text.primary),
        ));

        let detail_x = row_rect.origin.x + 164.0;
        let detail_w = (row_rect.size.x - 172.0).max(60.0);
        ctx.push(Draw2dCommand::text(
            Rect::new(detail_x, row_rect.origin.y + 3.0, detail_w, 16.0),
            &item.detail,
            9.5,
            color_of(theme.text.secondary),
        ));
    }

    ctx.len().saturating_sub(start)
}

pub fn push_wireframe_commands(
    state: &ScoreExportPreflightHudState,
    rect: Draw2dRect,
    theme: &StudioThemeTokens,
    ctx: &mut Draw2dContext,
) -> usize {
    let start = ctx.len();
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: color_of(theme.surface.panel),
        stroke: color_of(theme.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 160.0, 16.0),
        COPY_SECTION_PAGE_WIREFRAME,
        11.0,
        color_of(theme.text.primary),
    ));

    let (page_w_mm, page_h_mm) = state.paper_size.dimensions_mm(state.orientation);
    let box_x = rect.origin.x + 18.0;
    let box_y = rect.origin.y + 34.0;
    let box_w = (rect.size.x - 36.0).max(80.0);
    let box_h = (rect.size.y - 104.0).max(80.0);
    let scale = (box_w / page_w_mm).min(box_h / page_h_mm);
    let draw_w = (page_w_mm * scale).max(36.0);
    let draw_h = (page_h_mm * scale).max(36.0);
    let page_x = box_x + (box_w - draw_w) * 0.5;
    let page_y = box_y + (box_h - draw_h) * 0.5;

    let page_rect = Rect::new(page_x, page_y, draw_w, draw_h);
    ctx.push(Draw2dCommand::RoundedRect {
        rect: page_rect,
        radii: [3.0; 4],
        fill: color_of(theme.surface.overlay),
        stroke: color_of(theme.border.strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let gutter_px = (state.margins_mm.binding_gutter_mm.max(0.0) * scale).clamp(0.0, draw_w * 0.35);
    let gutter_x = if state.preview_odd_page {
        page_x
    } else {
        page_x + draw_w - gutter_px
    };
    if gutter_px > 0.5 {
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(gutter_x, page_y, gutter_px, draw_h),
            radii: [2.0; 4],
            fill: color_of(theme.status.warning_soft),
            stroke: token_none(),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }

    let left_m = (state.margins_mm.left_mm.max(0.0) * scale).clamp(0.0, draw_w * 0.45);
    let right_m = (state.margins_mm.right_mm.max(0.0) * scale).clamp(0.0, draw_w * 0.45);
    let top_m = (state.margins_mm.top_mm.max(0.0) * scale).clamp(0.0, draw_h * 0.45);
    let bot_m = (state.margins_mm.bottom_mm.max(0.0) * scale).clamp(0.0, draw_h * 0.45);
    let inner_x = if state.preview_odd_page {
        page_x + gutter_px + left_m
    } else {
        page_x + left_m
    };
    let inner_w = (draw_w - gutter_px - left_m - right_m).max(8.0);
    let inner_y = page_y + top_m;
    let inner_h = (draw_h - top_m - bot_m).max(8.0);

    ctx.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, inner_y, inner_w, inner_h),
        radii: [2.0; 4],
        fill: token_none(),
        stroke: color_of(theme.accent.primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for staff_idx in 0..3 {
        let sy = inner_y + 16.0 + staff_idx as f32 * (inner_h * 0.28).max(16.0);
        if sy + 10.0 < inner_y + inner_h {
            ctx.push(Draw2dCommand::Line {
                start: Vec2::new(inner_x + 6.0, sy),
                end: Vec2::new(inner_x + inner_w - 6.0, sy),
                color: color_of(theme.text.disabled),
                width: 1.0,
                opacity: 0.7,
            });
            ctx.push(Draw2dCommand::Line {
                start: Vec2::new(inner_x + 6.0, sy + 4.0),
                end: Vec2::new(inner_x + inner_w - 6.0, sy + 4.0),
                color: color_of(theme.text.disabled),
                width: 1.0,
                opacity: 0.7,
            });
        }
    }

    let info_y = rect.origin.y + rect.size.y - 62.0;
    let side_copy = if state.preview_odd_page {
        COPY_PAGE_ODD
    } else {
        COPY_PAGE_EVEN
    };
    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, info_y, rect.size.x - 24.0, 15.0),
        side_copy,
        9.5,
        color_of(theme.text.primary),
    ));

    let spec_line = format!(
        "{} · {}",
        state.paper_size.copy_label(),
        state.orientation.copy_label()
    );
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            info_y + 18.0,
            rect.size.x - 24.0,
            15.0,
        ),
        &spec_line,
        9.5,
        color_of(theme.text.secondary),
    ));

    let metric_line = format!(
        "{} · {}",
        format_gutter_label(state.margins_mm.binding_gutter_mm),
        format_staff_space_label(state.staff_space_mm)
    );
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            info_y + 36.0,
            rect.size.x - 24.0,
            15.0,
        ),
        &metric_line,
        9.5,
        color_of(theme.text.secondary),
    ));

    ctx.len().saturating_sub(start)
}

pub fn push_footer_commands(
    state: &ScoreExportPreflightHudState,
    audit: &PreflightAuditSummary,
    rect: Draw2dRect,
    theme: &StudioThemeTokens,
    ctx: &mut Draw2dContext,
) -> usize {
    let start = ctx.len();
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: color_of(theme.surface.panel),
        stroke: color_of(theme.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let folded_bars = state.active_part().map_or(0, |part| part.folded_rest_bars);
    let summary_text = format_summary_line(
        state.total_pages,
        folded_bars,
        audit.pass_count,
        audit.warning_count,
        audit.blocker_count,
    );
    let hide_text = if state.hide_empty_staves {
        COPY_HIDE_EMPTY_ON
    } else {
        COPY_HIDE_EMPTY_OFF
    };
    let left_line = format!("{COPY_SECTION_SUMMARY}：{summary_text} · {hide_text}");
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 13.0,
            (rect.size.x - 190.0).max(160.0),
            18.0,
        ),
        &left_line,
        10.0,
        color_of(theme.text.secondary),
    ));

    let readiness = if audit.blocker_count == 0 {
        COPY_EXPORT_READY
    } else {
        COPY_EXPORT_BLOCKED
    };
    ctx.push(Draw2dCommand::text(
        Rect::new(
            (rect.origin.x + rect.size.x - 170.0).max(rect.origin.x + 180.0),
            rect.origin.y + 13.0,
            158.0,
            18.0,
        ),
        readiness,
        10.0,
        color_of(severity_color(audit.overall, theme)),
    ));

    ctx.len().saturating_sub(start)
}
