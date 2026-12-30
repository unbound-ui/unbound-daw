use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::interp_compliance_view::copy::{
    badge_level_label, format_crosstalk_db, format_crosstalk_floor, format_exposure_value,
    format_footer_budget, format_latency_ms, format_limit_dba, format_limit_dbspl,
    format_limit_latency, format_peak_dbspl, format_summary_counts, format_suppressed_count,
    lookup_copy,
};
use crate::views::interp_compliance_view::state::{
    BoothComplianceRowVm, ComplianceBadgeLevel, ComplianceViewport,
    INTERP_COMPLIANCE_MAX_DRAW_COMMANDS, InterpComplianceViewState, MAX_VISIBLE_BOOTHS,
    MIN_CROSSTALK_ISOLATION_DB, RenderStats,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn badge_color(level: ComplianceBadgeLevel, tokens: &StudioThemeTokens) -> Draw2dColor {
    match level {
        ComplianceBadgeLevel::Pass => tokens.status.success.to_draw2d(),
        ComplianceBadgeLevel::Warning => tokens.status.warning.to_draw2d(),
        ComplianceBadgeLevel::Violation => tokens.status.error.to_draw2d(),
    }
}

fn badge_soft_fill(level: ComplianceBadgeLevel, tokens: &StudioThemeTokens) -> Draw2dColor {
    match level {
        ComplianceBadgeLevel::Pass => tokens.status.success_soft.to_draw2d(),
        ComplianceBadgeLevel::Warning => tokens.status.warning_soft.to_draw2d(),
        ComplianceBadgeLevel::Violation => tokens.status.error_soft.to_draw2d(),
    }
}

fn exposure_ratio(leq_8h_dba: f32, limit_dba: f32) -> f32 {
    if !leq_8h_dba.is_finite() || !limit_dba.is_finite() || limit_dba <= 0.0 {
        return 0.0;
    }
    (leq_8h_dba / (limit_dba * 1.15)).clamp(0.0, 1.0)
}

fn latency_ratio(latency_ms: f32, budget_ms: f32) -> f32 {
    if !latency_ms.is_finite() || !budget_ms.is_finite() || budget_ms <= 0.0 {
        return 0.0;
    }
    (latency_ms / (budget_ms * 1.25)).clamp(0.0, 1.0)
}

struct ColumnLayout {
    booth_x: f32,
    booth_w: f32,
    exposure_x: f32,
    exposure_w: f32,
    peak_x: f32,
    peak_w: f32,
    suppressed_x: f32,
    suppressed_w: f32,
    latency_x: f32,
    latency_w: f32,
    crosstalk_x: f32,
    crosstalk_w: f32,
    status_x: f32,
    status_w: f32,
}

impl ColumnLayout {
    fn from_inner(inner_x: f32, inner_w: f32) -> Self {
        let booth_w = (inner_w * 0.14).clamp(96.0, 180.0);
        let peak_w = (inner_w * 0.10).clamp(76.0, 120.0);
        let suppressed_w = (inner_w * 0.08).clamp(58.0, 96.0);
        let crosstalk_w = (inner_w * 0.09).clamp(68.0, 110.0);
        let status_w = (inner_w * 0.10).clamp(74.0, 112.0);
        let gap = 8.0;
        let fixed = booth_w + peak_w + suppressed_w + crosstalk_w + status_w + gap * 6.0;
        let flex = (inner_w - fixed).max(160.0);
        let exposure_w = flex * 0.56;
        let latency_w = flex * 0.44;

        let booth_x = inner_x + 8.0;
        let exposure_x = booth_x + booth_w + gap;
        let peak_x = exposure_x + exposure_w + gap;
        let suppressed_x = peak_x + peak_w + gap;
        let latency_x = suppressed_x + suppressed_w + gap;
        let crosstalk_x = latency_x + latency_w + gap;
        let status_x = crosstalk_x + crosstalk_w + gap;

        Self {
            booth_x,
            booth_w,
            exposure_x,
            exposure_w,
            peak_x,
            peak_w,
            suppressed_x,
            suppressed_w,
            latency_x,
            latency_w,
            crosstalk_x,
            crosstalk_w,
            status_x,
            status_w,
        }
    }
}

fn push_kpi_card(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    title: &str,
    value: &str,
    accent: Draw2dColor,
    tokens: &StudioThemeTokens,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x, rect.origin.y + 8.0, 3.0, rect.size.y - 16.0),
        radii: [2.0; 4],
        fill: accent,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 8.0,
            rect.size.x - 18.0,
            16.0,
        ),
        title,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 28.0,
            rect.size.x - 18.0,
            18.0,
        ),
        value,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));
}

fn push_booth_row(
    commands: &mut Vec<Draw2dCommand>,
    row: &BoothComplianceRowVm,
    index: usize,
    y: f32,
    row_h: f32,
    inner_x: f32,
    inner_w: f32,
    cols: &ColumnLayout,
    state: &InterpComplianceViewState,
    tokens: &StudioThemeTokens,
) {
    let transparent = Draw2dColor::Token(Token::NONE);
    let row_fill = if index % 2 == 0 {
        tokens.surface.card.to_draw2d()
    } else {
        tokens.surface.panel.to_draw2d()
    };
    let status_fg = badge_color(row.level, tokens);
    let status_bg = badge_soft_fill(row.level, tokens);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, y, inner_w, row_h),
        radii: [4.0; 4],
        fill: row_fill,
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 0.6,
        opacity: 1.0,
    });

    let text_h = 14.0;
    let text_y = y + (row_h - text_h) * 0.5;
    commands.push(Draw2dCommand::text(
        Rect::new(cols.booth_x, text_y, cols.booth_w, text_h),
        &row.booth_label,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    let bar_h = (row_h * 0.36).clamp(5.0, 10.0);
    let bar_y = y + (row_h - bar_h) * 0.5;
    let exp_bar_w = (cols.exposure_w - 104.0).max(40.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cols.exposure_x, bar_y, exp_bar_w, bar_h),
        radii: [2.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    let exp_fill_w =
        (exposure_ratio(row.leq_8h_dba, state.exposure_limit_dba) * exp_bar_w).max(2.0);
    let exp_color = if row.leq_8h_dba > state.exposure_limit_dba {
        tokens.acoustic_meter.red.to_draw2d()
    } else if row.leq_8h_dba >= state.exposure_limit_dba - 3.0 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    };
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            cols.exposure_x + 1.0,
            bar_y + 1.0,
            (exp_fill_w - 2.0).max(2.0),
            (bar_h - 2.0).max(3.0),
        ),
        radii: [2.0; 4],
        fill: exp_color,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let exp_limit_x = cols.exposure_x
        + exposure_ratio(state.exposure_limit_dba, state.exposure_limit_dba) * exp_bar_w;
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(exp_limit_x, bar_y - 2.0),
        end: Vec2::new(exp_limit_x, bar_y + bar_h + 2.0),
        color: tokens.acoustic_meter.peak_hold.to_draw2d(),
        width: 1.0,
        opacity: 0.9,
    });
    let exp_text = format_exposure_value(row.leq_8h_dba, row.dose_percent);
    commands.push(Draw2dCommand::text(
        Rect::new(cols.exposure_x + exp_bar_w + 6.0, text_y, 96.0, text_h),
        &exp_text,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let peak_color = if row.max_peak_dbspl > state.shock_limit_dbspl {
        tokens.status.error.to_draw2d()
    } else {
        tokens.text.primary.to_draw2d()
    };
    let peak_text = format_peak_dbspl(row.max_peak_dbspl);
    commands.push(Draw2dCommand::text(
        Rect::new(cols.peak_x, text_y, cols.peak_w, text_h),
        &peak_text,
        9.5,
        peak_color,
    ));

    let sup_h = (row_h - 6.0).clamp(12.0, 18.0);
    let sup_y = y + (row_h - sup_h) * 0.5;
    let sup_bg = if row.shock_suppressed_count > 0 {
        tokens.status.warning_soft.to_draw2d()
    } else {
        tokens.surface.overlay.to_draw2d()
    };
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cols.suppressed_x, sup_y, cols.suppressed_w, sup_h),
        radii: [3.0; 4],
        fill: sup_bg,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let sup_text = format_suppressed_count(row.shock_suppressed_count);
    commands.push(Draw2dCommand::text(
        Rect::new(
            cols.suppressed_x + 4.0,
            sup_y + (sup_h - 12.0) * 0.5,
            cols.suppressed_w - 8.0,
            12.0,
        ),
        &sup_text,
        9.0,
        tokens.text.primary.to_draw2d(),
    ));

    let lat_bar_w = (cols.latency_w - 64.0).max(32.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cols.latency_x, bar_y, lat_bar_w, bar_h),
        radii: [2.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    let lat_fill_w =
        (latency_ratio(row.relay_latency_ms, state.latency_budget_ms) * lat_bar_w).max(2.0);
    let lat_color = if row.relay_latency_ms > state.latency_budget_ms {
        tokens.status.error.to_draw2d()
    } else if row.relay_latency_ms >= state.latency_budget_ms * 0.85 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            cols.latency_x + 1.0,
            bar_y + 1.0,
            (lat_fill_w - 2.0).max(2.0),
            (bar_h - 2.0).max(3.0),
        ),
        radii: [2.0; 4],
        fill: lat_color,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let lat_limit_x = cols.latency_x
        + latency_ratio(state.latency_budget_ms, state.latency_budget_ms) * lat_bar_w;
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(lat_limit_x, bar_y - 2.0),
        end: Vec2::new(lat_limit_x, bar_y + bar_h + 2.0),
        color: tokens.acoustic_meter.peak_hold.to_draw2d(),
        width: 1.0,
        opacity: 0.9,
    });
    let lat_text = format_latency_ms(row.relay_latency_ms);
    commands.push(Draw2dCommand::text(
        Rect::new(cols.latency_x + lat_bar_w + 6.0, text_y, 56.0, text_h),
        &lat_text,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let xt_color = if row.crosstalk_isolation_db < MIN_CROSSTALK_ISOLATION_DB {
        tokens.status.error.to_draw2d()
    } else {
        tokens.text.primary.to_draw2d()
    };
    let xt_text = format_crosstalk_db(row.crosstalk_isolation_db);
    commands.push(Draw2dCommand::text(
        Rect::new(cols.crosstalk_x, text_y, cols.crosstalk_w, text_h),
        &xt_text,
        9.5,
        xt_color,
    ));

    let badge_h = (row_h - 6.0).clamp(12.0, 18.0);
    let badge_y = y + (row_h - badge_h) * 0.5;
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            cols.status_x,
            badge_y,
            (cols.status_w - 8.0).max(48.0),
            badge_h,
        ),
        radii: [4.0; 4],
        fill: status_bg,
        stroke: status_fg,
        stroke_width: 0.8,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            cols.status_x + 6.0,
            badge_y + (badge_h - 12.0) * 0.5,
            (cols.status_w - 20.0).max(36.0),
            12.0,
        ),
        badge_level_label(row.level),
        9.0,
        status_fg,
    ));
}

#[must_use]
pub fn render_interp_compliance_view(
    state: &InterpComplianceViewState,
    viewport: ComplianceViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let transparent = Draw2dColor::Token(Token::NONE);
    let vp = viewport.sanitized();
    let pad = 16.0;
    let inner_x = pad;
    let inner_w = (vp.width - pad * 2.0).max(560.0);

    let mut commands = Vec::with_capacity(640);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, vp.width, vp.height),
        radii: [0.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_h = 52.0;
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, 12.0, inner_w, header_h),
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(inner_x + 14.0, 20.0, 320.0, 20.0),
        lookup_copy("title"),
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(inner_x + 14.0, 41.0, 320.0, 14.0),
        &state.session_label,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let (pass_count, warn_count, fail_count) = state.effective_counts();
    let summary_text = format_summary_counts(pass_count, warn_count, fail_count);
    let export_w = 132.0;
    let export_x = inner_x + inner_w - export_w - 12.0;
    let summary_w = 196.0;
    let summary_x = export_x - summary_w - 10.0;

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(summary_x, 24.0, summary_w, 28.0),
        radii: [5.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(summary_x + 10.0, 31.0, summary_w - 20.0, 14.0),
        &summary_text,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(export_x, 24.0, export_w, 28.0),
        radii: [5.0; 4],
        fill: tokens.accent.soft.to_draw2d(),
        stroke: tokens.accent.primary.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(export_x + 10.0, 31.0, export_w - 20.0, 14.0),
        lookup_copy("export_csv"),
        10.0,
        tokens.accent.primary.to_draw2d(),
    ));

    let kpi_y = 74.0;
    let kpi_h = 54.0;
    let kpi_gap = 10.0;
    let kpi_w = (inner_w - kpi_gap * 3.0) / 4.0;
    let dba_text = format_limit_dba(state.exposure_limit_dba);
    let peak_text = format_limit_dbspl(state.shock_limit_dbspl);
    let latency_text = format_limit_latency(state.latency_budget_ms);
    let xt_text = format_crosstalk_floor();

    push_kpi_card(
        &mut commands,
        Rect::new(inner_x, kpi_y, kpi_w, kpi_h),
        lookup_copy("exposure_section"),
        &dba_text,
        tokens.acoustic_meter.green.to_draw2d(),
        tokens,
    );
    push_kpi_card(
        &mut commands,
        Rect::new(inner_x + kpi_w + kpi_gap, kpi_y, kpi_w, kpi_h),
        lookup_copy("shock_section"),
        &peak_text,
        tokens.status.warning.to_draw2d(),
        tokens,
    );
    push_kpi_card(
        &mut commands,
        Rect::new(inner_x + (kpi_w + kpi_gap) * 2.0, kpi_y, kpi_w, kpi_h),
        lookup_copy("latency_section"),
        &latency_text,
        tokens.accent.primary.to_draw2d(),
        tokens,
    );
    push_kpi_card(
        &mut commands,
        Rect::new(inner_x + (kpi_w + kpi_gap) * 3.0, kpi_y, kpi_w, kpi_h),
        lookup_copy("crosstalk_section"),
        &xt_text,
        tokens.status.success.to_draw2d(),
        tokens,
    );

    let table_y = kpi_y + kpi_h + 12.0;
    let footer_h = 30.0;
    let table_h = (vp.height - table_y - footer_h - 18.0).max(160.0);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, table_y, inner_w, table_h),
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let cols = ColumnLayout::from_inner(inner_x + 8.0, inner_w - 16.0);
    let col_header_y = table_y + 10.0;
    commands.push(Draw2dCommand::text(
        Rect::new(cols.booth_x, col_header_y, cols.booth_w, 14.0),
        lookup_copy("col_booth"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(cols.exposure_x, col_header_y, cols.exposure_w, 14.0),
        lookup_copy("col_exposure"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(cols.peak_x, col_header_y, cols.peak_w, 14.0),
        lookup_copy("col_peak"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(cols.suppressed_x, col_header_y, cols.suppressed_w, 14.0),
        lookup_copy("col_suppressed"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(cols.latency_x, col_header_y, cols.latency_w, 14.0),
        lookup_copy("col_latency"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(cols.crosstalk_x, col_header_y, cols.crosstalk_w, 14.0),
        lookup_copy("col_crosstalk"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(cols.status_x, col_header_y, cols.status_w, 14.0),
        lookup_copy("col_status"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x + 8.0, col_header_y + 18.0),
        end: Vec2::new(inner_x + inner_w - 8.0, col_header_y + 18.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let mut rows_rendered = 0usize;
    let body_y = col_header_y + 24.0;
    let body_h = (table_y + table_h - body_y - 8.0).max(80.0);

    if state.rows.is_empty() {
        let empty_w = 340.0;
        let empty_h = 56.0;
        let empty_x = inner_x + (inner_w - empty_w) * 0.5;
        let empty_y = body_y + (body_h - empty_h) * 0.5;
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(empty_x, empty_y, empty_w, empty_h),
            radii: [6.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(empty_x + 20.0, empty_y + 20.0, empty_w - 40.0, 16.0),
            lookup_copy("empty_telemetry"),
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        let limit = state.rows.len().min(MAX_VISIBLE_BOOTHS);
        let row_gap = 2.0;
        let row_h = ((body_h - row_gap * (limit.saturating_sub(1) as f32)) / limit as f32)
            .clamp(16.0, 28.0);
        let max_rows_reserve = INTERP_COMPLIANCE_MAX_DRAW_COMMANDS.saturating_sub(8);
        for (idx, row) in state.rows.iter().take(limit).enumerate() {
            if commands.len() + 16 > max_rows_reserve {
                break;
            }
            let ry = body_y + idx as f32 * (row_h + row_gap);
            push_booth_row(
                &mut commands,
                row,
                idx,
                ry,
                row_h,
                inner_x + 8.0,
                inner_w - 16.0,
                &cols,
                state,
                tokens,
            );
            rows_rendered += 1;
        }
    }

    let footer_y = vp.height - footer_h - 8.0;
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, footer_y, inner_w, footer_h),
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.divider.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(inner_x + 12.0, footer_y + 8.0, 360.0, 14.0),
        lookup_copy("footer_standard"),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let projected_total = commands.len() + 1;
    let footer_right = format_footer_budget(
        projected_total,
        INTERP_COMPLIANCE_MAX_DRAW_COMMANDS,
        theme.display_name(),
    );
    commands.push(Draw2dCommand::text(
        Rect::new(inner_x + inner_w - 240.0, footer_y + 8.0, 228.0, 14.0),
        &footer_right,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let total_commands = commands.len();
    let stats = RenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= INTERP_COMPLIANCE_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}
