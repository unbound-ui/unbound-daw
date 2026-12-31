use crate::views::studio_theme::StudioThemeTokens;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::lookup_copy;
use super::state::{
    BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS, LedgerActionStatus, LedgerConditionGrade,
    MAX_VISIBLE_LEDGER_ROWS, SafetyLedgerFilter, SafetyLedgerPanelState, SafetyLedgerRenderStats,
    SafetyLedgerRowVm, SafetyLedgerViewState, SafetyLedgerViewport,
};

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn push_rounded(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_label(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: &str,
    font_size: f32,
    color: Draw2dColor,
) {
    cmds.push(Draw2dCommand::text(
        clamped_rect(x, y, w, h),
        text,
        font_size,
        color,
    ));
}

fn push_badge(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    bg: Draw2dColor,
    border: Draw2dColor,
    fg: Draw2dColor,
) {
    let transparent = Draw2dColor::Token(Token::NONE);
    push_rounded(cmds, x, y, w, h, h * 0.5, bg, border, 1.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 11.0, y + h * 0.5),
        radius: 3.5,
        fill: fg,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    push_label(
        cmds,
        x + 20.0,
        y + (h - 14.0) * 0.5,
        w - 26.0,
        16.0,
        label,
        11.0,
        fg,
    );
}

fn format_f64_fixed(val: f64, decimals: usize) -> String {
    if val.is_finite() {
        format!("{:.*}", decimals, val)
    } else {
        String::from("--")
    }
}

fn grade_colors(
    grade: LedgerConditionGrade,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match grade {
        LedgerConditionGrade::GradeOne | LedgerConditionGrade::GradeTwo => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        LedgerConditionGrade::GradeThree => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        LedgerConditionGrade::GradeFour | LedgerConditionGrade::GradeFive => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    }
}

fn status_colors(
    status: LedgerActionStatus,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match status {
        LedgerActionStatus::VerifiedClosed => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        LedgerActionStatus::InProgress => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        LedgerActionStatus::Scheduled => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        LedgerActionStatus::Deferred => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    }
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    value: &str,
    accent: Draw2dColor,
    tokens: &StudioThemeTokens,
    progress_ratio: Option<f32>,
) {
    let transparent = Draw2dColor::Token(Token::NONE);
    push_rounded(
        cmds,
        x,
        y,
        w,
        h,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_rounded(
        cmds,
        x + 12.0,
        y + 12.0,
        4.0,
        h - 24.0,
        2.0,
        accent,
        transparent,
        0.0,
    );
    push_label(
        cmds,
        x + 26.0,
        y + 12.0,
        w - 38.0,
        18.0,
        title,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_label(
        cmds,
        x + 26.0,
        y + 36.0,
        w - 38.0,
        28.0,
        value,
        22.0,
        tokens.text.primary.to_draw2d(),
    );
    if let Some(ratio) = progress_ratio {
        let clamped = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar_x = x + 26.0;
        let bar_y = y + h - 18.0;
        let bar_w = (w - 42.0).max(20.0);
        push_rounded(
            cmds,
            bar_x,
            bar_y,
            bar_w,
            6.0,
            3.0,
            tokens.acoustic_meter.track_bg.to_draw2d(),
            transparent,
            0.0,
        );
        push_rounded(
            cmds,
            bar_x,
            bar_y,
            bar_w * clamped,
            6.0,
            3.0,
            accent,
            transparent,
            0.0,
        );
    }
}

fn push_ledger_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &SafetyLedgerRowVm,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    selected: bool,
    zebra: bool,
    tokens: &StudioThemeTokens,
) {
    let transparent = Draw2dColor::Token(Token::NONE);
    let row_bg = if selected {
        tokens.accent.selection_fill.to_draw2d()
    } else if zebra {
        tokens.surface.overlay.to_draw2d()
    } else {
        tokens.surface.panel.to_draw2d()
    };
    let row_border = if selected {
        tokens.accent.selection_border.to_draw2d()
    } else {
        transparent
    };
    push_rounded(
        cmds,
        x,
        y,
        w,
        h - 2.0,
        5.0,
        row_bg,
        row_border,
        if selected { 1.0 } else { 0.0 },
    );

    let (grade_fg, grade_bg) = grade_colors(row.condition_grade, tokens);
    let (act_fg, act_bg) = status_colors(row.action_status, tokens);
    let is_alert = row.is_open_alert();

    if selected || is_alert {
        let strip = if is_alert {
            grade_fg
        } else {
            tokens.accent.primary.to_draw2d()
        };
        push_rounded(
            cmds,
            x + 2.0,
            y + 4.0,
            3.0,
            h - 10.0,
            1.5,
            strip,
            transparent,
            0.0,
        );
    }

    let text_primary = tokens.text.primary.to_draw2d();
    let text_secondary = tokens.text.secondary.to_draw2d();
    let ty = y + (h - 18.0) * 0.5;
    let cw = w / 100.0;

    push_label(
        cmds,
        x + cw * 1.5,
        ty,
        cw * 10.0,
        18.0,
        &row.member_id,
        12.0,
        text_primary,
    );
    let kind_text = format!("{} · {}", row.member_kind.label_zh(), row.span_label);
    push_label(
        cmds,
        x + cw * 12.0,
        ty,
        cw * 21.0,
        18.0,
        &kind_text,
        12.0,
        text_secondary,
    );
    let breaks_text = format!("{}/{}", row.cumulative_wire_breaks, row.total_wires);
    push_label(
        cmds,
        x + cw * 34.0,
        ty,
        cw * 9.0,
        18.0,
        &breaks_text,
        12.0,
        if row.cumulative_wire_breaks > 0 {
            grade_fg
        } else {
            text_primary
        },
    );
    push_label(
        cmds,
        x + cw * 44.0,
        ty,
        cw * 8.0,
        18.0,
        &format_f64_fixed(row.latest_b_value, 2),
        12.0,
        if row.latest_b_value < 1.2 {
            tokens.status.error.to_draw2d()
        } else {
            text_primary
        },
    );
    push_label(
        cmds,
        x + cw * 52.5,
        ty,
        cw * 8.0,
        18.0,
        &format_f64_fixed(row.health_score, 1),
        12.0,
        text_primary,
    );

    let bar_x = x + cw * 61.0;
    let bar_w = (cw * 12.0).max(40.0);
    let bar_y = y + (h - 8.0) * 0.5;
    push_rounded(
        cmds,
        bar_x,
        bar_y,
        bar_w,
        8.0,
        4.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        transparent,
        0.0,
    );
    let ratio = if row.health_score.is_finite() {
        (row.health_score as f32 / 100.0).clamp(0.06, 1.0)
    } else {
        0.2
    };
    push_rounded(
        cmds,
        bar_x,
        bar_y,
        bar_w * ratio,
        8.0,
        4.0,
        grade_fg,
        transparent,
        0.0,
    );

    push_badge(
        cmds,
        x + cw * 74.5,
        y + (h - 22.0) * 0.5,
        (cw * 11.5).max(84.0),
        22.0,
        row.condition_grade.label_zh(),
        grade_bg,
        grade_fg,
        grade_fg,
    );
    push_badge(
        cmds,
        x + cw * 87.0,
        y + (h - 22.0) * 0.5,
        (cw * 11.5).max(84.0),
        22.0,
        row.action_status.label_zh(),
        act_bg,
        act_fg,
        act_fg,
    );
}

pub fn render_bridge_shm_safety_ledger_panel(
    panel: &SafetyLedgerPanelState,
    tokens: &StudioThemeTokens,
    out: &mut Vec<Draw2dCommand>,
) -> SafetyLedgerRenderStats {
    let transparent = Draw2dColor::Token(Token::NONE);
    let start_len = out.len();

    if !panel.viewport.is_valid() {
        return SafetyLedgerRenderStats {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        };
    }

    let vw = panel.viewport.width;
    let vh = panel.viewport.height;
    let pad = 16.0;
    let content_w = (vw - pad * 2.0).max(320.0);

    out.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, vw, vh),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_h = 62.0;
    push_rounded(
        out,
        pad,
        pad,
        content_w,
        header_h,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_rounded(
        out,
        pad + 14.0,
        pad + 14.0,
        5.0,
        header_h - 28.0,
        2.5,
        tokens.accent.primary.to_draw2d(),
        transparent,
        0.0,
    );
    push_label(
        out,
        pad + 28.0,
        pad + 11.0,
        content_w * 0.5,
        22.0,
        lookup_copy("title"),
        18.0,
        tokens.text.primary.to_draw2d(),
    );
    let subtitle = if panel.summary.bridge_name.is_empty() {
        String::from(lookup_copy("subtitle"))
    } else {
        format!(
            "{}  ·  {}",
            panel.summary.bridge_name,
            lookup_copy("subtitle")
        )
    };
    push_label(
        out,
        pad + 28.0,
        pad + 36.0,
        content_w * 0.55,
        18.0,
        &subtitle,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );

    let open_alerts = panel.open_alert_rows_count();
    let overall_safe = open_alerts == 0;
    let badge_label = if overall_safe {
        lookup_copy("badge_safe")
    } else {
        lookup_copy("badge_alert")
    };
    let badge_fg = if overall_safe {
        tokens.status.success.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    let badge_bg = if overall_safe {
        tokens.status.success_soft.to_draw2d()
    } else {
        tokens.status.error_soft.to_draw2d()
    };
    let badge_w = 106.0;
    push_badge(
        out,
        pad + content_w - badge_w - 16.0,
        pad + 18.0,
        badge_w,
        26.0,
        badge_label,
        badge_bg,
        badge_fg,
        badge_fg,
    );

    let checksum_w = 246.0;
    let checksum_x = pad + content_w - badge_w - checksum_w - 28.0;
    push_rounded(
        out,
        checksum_x,
        pad + 16.0,
        checksum_w,
        30.0,
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );
    let checksum_text = format!("{}: {}", lookup_copy("label_checksum"), panel.checksum_hex);
    push_label(
        out,
        checksum_x + 10.0,
        pad + 23.0,
        checksum_w - 20.0,
        16.0,
        &checksum_text,
        11.0,
        tokens.lcd.primary_digits.to_draw2d(),
    );

    let total_members = panel.effective_total_members();
    let mean_health = panel.effective_mean_health();
    let total_breaks = panel.total_wire_breaks();

    let kpi_y = pad + header_h + 14.0;
    let kpi_h = 88.0;
    let kpi_gap = 12.0;
    let kpi_w = (content_w - kpi_gap * 3.0) * 0.25;

    push_kpi_card(
        out,
        pad,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_total_members"),
        &format!("{} {}", total_members, lookup_copy("unit_items")),
        tokens.accent.primary.to_draw2d(),
        tokens,
        None,
    );
    let alert_accent = if open_alerts > 0 {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    push_kpi_card(
        out,
        pad + (kpi_w + kpi_gap),
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_open_alerts"),
        &format!("{} {}", open_alerts, lookup_copy("unit_items")),
        alert_accent,
        tokens,
        None,
    );
    let health_accent = if mean_health >= 80.0 {
        tokens.status.success.to_draw2d()
    } else if mean_health >= 60.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    push_kpi_card(
        out,
        pad + (kpi_w + kpi_gap) * 2.0,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_mean_health"),
        &format!(
            "{} {}",
            format_f64_fixed(mean_health, 1),
            lookup_copy("unit_points")
        ),
        health_accent,
        tokens,
        Some((mean_health as f32) / 100.0),
    );
    let breaks_accent = if total_breaks >= 10 {
        tokens.status.error.to_draw2d()
    } else if total_breaks > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    push_kpi_card(
        out,
        pad + (kpi_w + kpi_gap) * 3.0,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_wire_breaks"),
        &format!("{} {}", total_breaks, lookup_copy("unit_wires")),
        breaks_accent,
        tokens,
        Some(((total_breaks as f32) / 40.0).clamp(0.0, 1.0)),
    );

    let toolbar_y = kpi_y + kpi_h + 14.0;
    let toolbar_h = 44.0;
    push_rounded(
        out,
        pad,
        toolbar_y,
        content_w,
        toolbar_h,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let filters = [
        (SafetyLedgerFilter::All, "filter_all"),
        (SafetyLedgerFilter::OpenAlerts, "filter_alerts"),
        (SafetyLedgerFilter::HighRiskOnly, "filter_high_risk"),
        (SafetyLedgerFilter::VerifiedClosed, "filter_closed"),
    ];
    let mut fx = pad + 10.0;
    for &(filter_kind, key) in &filters {
        let active = panel.filter == filter_kind;
        let fw = 98.0;
        let fill = if active {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let border = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.control_border.to_draw2d()
        };
        let fg = if active {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        push_rounded(out, fx, toolbar_y + 7.0, fw, 30.0, 6.0, fill, border, 1.0);
        push_label(
            out,
            fx + 14.0,
            toolbar_y + 14.0,
            fw - 20.0,
            16.0,
            lookup_copy(key),
            12.0,
            fg,
        );
        fx += fw + 8.0;
    }

    let actions = [
        (
            "action_export",
            96.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.strong.to_draw2d(),
            tokens.text.primary.to_draw2d(),
        ),
        (
            "action_verify",
            96.0,
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
        ),
        (
            "action_dispatch",
            96.0,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
            tokens.text.on_accent.to_draw2d(),
        ),
    ];
    let mut ax = pad + content_w - 10.0;
    for &(key, aw, bg, border, fg) in &actions {
        ax -= aw;
        push_rounded(out, ax, toolbar_y + 7.0, aw, 30.0, 6.0, bg, border, 1.0);
        push_label(
            out,
            ax + 14.0,
            toolbar_y + 14.0,
            aw - 24.0,
            16.0,
            lookup_copy(key),
            12.0,
            fg,
        );
        ax -= 8.0;
    }

    let table_y = toolbar_y + toolbar_h + 14.0;
    let footer_h = 40.0;
    let table_h = (vh - table_y - footer_h - pad - 12.0).max(120.0);
    push_rounded(
        out,
        pad,
        table_y,
        content_w,
        table_h,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let col_header_h = 34.0;
    let inner_x = pad + 10.0;
    let inner_w = content_w - 20.0;
    let cw = inner_w / 100.0;
    push_rounded(
        out,
        inner_x,
        table_y + 8.0,
        inner_w,
        col_header_h,
        6.0,
        tokens.surface.card.to_draw2d(),
        transparent,
        0.0,
    );
    let cols = [
        (1.5, 10.0, "col_member"),
        (12.0, 21.0, "col_kind"),
        (34.0, 9.0, "col_breaks"),
        (44.0, 8.0, "col_b_value"),
        (52.5, 8.0, "col_health"),
        (61.0, 12.0, "col_margin"),
        (74.5, 11.5, "col_grade"),
        (87.0, 11.5, "col_status"),
    ];
    for &(pct_x, pct_w, key) in &cols {
        push_label(
            out,
            inner_x + cw * pct_x,
            table_y + 17.0,
            cw * pct_w,
            16.0,
            lookup_copy(key),
            12.0,
            tokens.text.secondary.to_draw2d(),
        );
    }

    out.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, table_y + col_header_h + 12.0),
        end: Vec2::new(inner_x + inner_w, table_y + col_header_h + 12.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let filtered = panel.filtered_rows();
    let mut rows_rendered = 0usize;
    let body_top = table_y + col_header_h + 18.0;
    let body_h = (table_h - col_header_h - 28.0).max(40.0);

    if filtered.is_empty() {
        let empty_w = (inner_w * 0.52).min(480.0);
        let empty_h = 84.0;
        let empty_x = inner_x + (inner_w - empty_w) * 0.5;
        let empty_y = body_top + (body_h - empty_h) * 0.5;
        push_rounded(
            out,
            empty_x,
            empty_y,
            empty_w,
            empty_h,
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.strong.to_draw2d(),
            1.0,
        );
        push_label(
            out,
            empty_x + 28.0,
            empty_y + 32.0,
            empty_w - 56.0,
            20.0,
            lookup_copy("empty_hint"),
            14.0,
            tokens.text.secondary.to_draw2d(),
        );
    } else {
        let row_h = 36.0;
        let max_by_height = ((body_h / row_h).floor() as usize).max(1);
        let max_rows = max_by_height.min(MAX_VISIBLE_LEDGER_ROWS);
        let row_budget = 20usize;
        let footer_reserve = 8usize;
        for (idx, row) in filtered.iter().take(max_rows).enumerate() {
            let used = out.len().saturating_sub(start_len);
            if used + row_budget + footer_reserve > BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS {
                break;
            }
            let ry = body_top + idx as f32 * row_h;
            let selected = panel
                .selected_member_id
                .as_deref()
                .is_some_and(|sel| sel == row.member_id);
            push_ledger_row(
                out,
                row,
                inner_x,
                ry,
                inner_w,
                row_h,
                selected,
                idx % 2 == 1,
                tokens,
            );
            rows_rendered += 1;
        }
    }

    let footer_y = vh - pad - footer_h;
    push_rounded(
        out,
        pad,
        footer_y,
        content_w,
        footer_h,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let selected_text = match panel.selected_member_id.as_deref() {
        Some(member_id) => format!("{}: {}", lookup_copy("footer_selected"), member_id),
        None => format!(
            "{}: {}",
            lookup_copy("footer_selected"),
            lookup_copy("footer_none_selected")
        ),
    };
    push_label(
        out,
        pad + 16.0,
        footer_y + 12.0,
        280.0,
        16.0,
        &selected_text,
        11.0,
        tokens.text.secondary.to_draw2d(),
    );

    let projected = out.len().saturating_sub(start_len) + 1;
    let budget_label = if projected <= BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS {
        lookup_copy("budget_ok")
    } else {
        lookup_copy("budget_over")
    };
    let footer_right = format!(
        "{}: {}/{} ({})",
        lookup_copy("footer_budget"),
        projected,
        BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS,
        budget_label
    );
    push_label(
        out,
        pad + content_w - 280.0,
        footer_y + 12.0,
        264.0,
        16.0,
        &footer_right,
        11.0,
        tokens.text.secondary.to_draw2d(),
    );

    let total_commands = out.len().saturating_sub(start_len);
    SafetyLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS,
    }
}

pub fn render_bridge_shm_safety_ledger(
    state: &SafetyLedgerViewState,
    tokens: &StudioThemeTokens,
    out: &mut Vec<Draw2dCommand>,
) {
    let panel = SafetyLedgerPanelState {
        summary: state.clone(),
        viewport: SafetyLedgerViewport::DEFAULT,
        filter: SafetyLedgerFilter::All,
        selected_member_id: None,
        checksum_hex: String::from("0xcbf29ce484222325"),
        rows: Vec::new(),
    };
    let stats = render_bridge_shm_safety_ledger_panel(&panel, tokens, out);
    debug_assert!(stats.within_budget);
    debug_assert!(stats.total_commands <= BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS);
}
