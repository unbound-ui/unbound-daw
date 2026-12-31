use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::lookup_copy;
use super::state::{
    AIRCRAFT_NOISE_CERT_MAX_DRAW_COMMANDS, AircraftCertRowVm, AircraftNoiseCertViewState,
    CertLedgerFilter, CertLedgerRenderStats, CertLedgerViewport, MAX_VISIBLE_CERT_ROWS,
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
    let color_none = Draw2dColor::Token(Token::NONE);
    push_rounded(cmds, x, y, w, h, h * 0.5, bg, border, 1.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 11.0, y + h * 0.5),
        radius: 3.5,
        fill: fg,
        stroke: color_none,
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

fn format_epnl(val: f32) -> String {
    if val.is_finite() {
        format!("{:.2}", val)
    } else {
        String::from("--")
    }
}

fn format_signed_margin(val: f32) -> String {
    if !val.is_finite() {
        String::from("--")
    } else if val >= 0.0 {
        format!("+{:.2}", val)
    } else {
        format!("{:.2}", val)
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
    let color_none = Draw2dColor::Token(Token::NONE);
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
        color_none,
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
            color_none,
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
            color_none,
            0.0,
        );
    }
}

fn push_cert_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &AircraftCertRowVm,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    selected: bool,
    zebra: bool,
    tokens: &StudioThemeTokens,
) {
    let color_none = Draw2dColor::Token(Token::NONE);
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
        color_none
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

    let status_fg = if row.exceeded {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let status_bg = if row.exceeded {
        tokens.status.error_soft.to_draw2d()
    } else {
        tokens.status.success_soft.to_draw2d()
    };
    if selected || row.exceeded {
        let strip_color = if row.exceeded {
            status_fg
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
            strip_color,
            color_none,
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
        cw * 6.0,
        18.0,
        &row.run_id.to_string(),
        12.0,
        text_secondary,
    );
    push_label(
        cmds,
        x + cw * 8.0,
        ty,
        cw * 10.5,
        18.0,
        &row.aircraft_reg_code,
        12.0,
        text_primary,
    );
    push_label(
        cmds,
        x + cw * 19.0,
        ty,
        cw * 12.5,
        18.0,
        &row.point_label_zh,
        12.0,
        text_primary,
    );
    push_label(
        cmds,
        x + cw * 32.0,
        ty,
        cw * 9.0,
        18.0,
        &format_epnl(row.measured_epnl),
        12.0,
        text_primary,
    );
    push_label(
        cmds,
        x + cw * 41.5,
        ty,
        cw * 8.5,
        18.0,
        &format_epnl(row.limit_epnl),
        12.0,
        text_secondary,
    );

    let bar_x = x + cw * 51.0;
    let bar_w = (cw * 13.0).max(36.0);
    let bar_y = y + (h - 8.0) * 0.5;
    push_rounded(
        cmds,
        bar_x,
        bar_y,
        bar_w,
        8.0,
        4.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        color_none,
        0.0,
    );
    let ratio =
        if row.limit_epnl.is_finite() && row.limit_epnl > 0.0 && row.measured_epnl.is_finite() {
            (row.measured_epnl / (row.limit_epnl + 6.0)).clamp(0.08, 1.0)
        } else {
            0.5
        };
    push_rounded(
        cmds,
        bar_x,
        bar_y,
        bar_w * ratio,
        8.0,
        4.0,
        status_fg,
        color_none,
        0.0,
    );

    let margin_txt = format_signed_margin(row.margin_epndb);
    push_label(
        cmds,
        x + cw * 65.5,
        ty,
        cw * 9.0,
        18.0,
        &margin_txt,
        12.0,
        status_fg,
    );
    push_badge(
        cmds,
        x + cw * 75.0,
        y + (h - 24.0) * 0.5,
        (cw * 12.0).max(86.0),
        22.0,
        &row.verdict_label_zh,
        status_bg,
        status_fg,
        status_fg,
    );
    push_label(
        cmds,
        x + cw * 88.5,
        ty,
        cw * 10.5,
        18.0,
        &row.audit_label_zh,
        12.0,
        text_secondary,
    );
}

pub fn render_aircraft_noise_cert_view(
    state: &AircraftNoiseCertViewState,
    viewport: CertLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, CertLedgerRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let color_none = Draw2dColor::Token(Token::NONE);

    if !viewport.is_valid() {
        return (
            Vec::new(),
            CertLedgerRenderStats {
                total_commands: 0,
                rows_rendered: 0,
                within_budget: true,
            },
        );
    }

    let vw = viewport.width;
    let vh = viewport.height;
    let pad = 16.0;
    let content_w = (vw - pad * 2.0).max(320.0);
    let mut cmds: Vec<Draw2dCommand> = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, vw, vh),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_h = 62.0;
    push_rounded(
        &mut cmds,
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
        &mut cmds,
        pad + 14.0,
        pad + 14.0,
        5.0,
        header_h - 28.0,
        2.5,
        tokens.accent.primary.to_draw2d(),
        color_none,
        0.0,
    );
    push_label(
        &mut cmds,
        pad + 28.0,
        pad + 11.0,
        content_w * 0.5,
        22.0,
        lookup_copy("panel_title"),
        18.0,
        tokens.text.primary.to_draw2d(),
    );
    let subtitle = format!("{}  ·  {}", state.project_code, state.chapter_label_zh);
    push_label(
        &mut cmds,
        pad + 28.0,
        pad + 36.0,
        content_w * 0.55,
        18.0,
        &subtitle,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );

    let verdict_label = if state.overall_compliant {
        lookup_copy("badge_compliant")
    } else {
        lookup_copy("badge_exceeded")
    };
    let verdict_fg = if state.overall_compliant {
        tokens.status.success.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    let verdict_bg = if state.overall_compliant {
        tokens.status.success_soft.to_draw2d()
    } else {
        tokens.status.error_soft.to_draw2d()
    };
    let badge_w = 104.0;
    push_badge(
        &mut cmds,
        pad + content_w - badge_w - 16.0,
        pad + 18.0,
        badge_w,
        26.0,
        verdict_label,
        verdict_bg,
        verdict_fg,
        verdict_fg,
    );

    let checksum_pill_w = 246.0;
    let checksum_x = pad + content_w - badge_w - checksum_pill_w - 28.0;
    push_rounded(
        &mut cmds,
        checksum_x,
        pad + 16.0,
        checksum_pill_w,
        30.0,
        6.0,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );
    let checksum_text = format!("{}: {}", lookup_copy("label_checksum"), state.checksum_hex);
    push_label(
        &mut cmds,
        checksum_x + 10.0,
        pad + 23.0,
        checksum_pill_w - 20.0,
        16.0,
        &checksum_text,
        11.0,
        tokens.lcd.primary_digits.to_draw2d(),
    );

    let filtered = state.filtered_rows();
    let exceeded = state.exceeded_count();
    let kpi_y = pad + header_h + 14.0;
    let kpi_h = 88.0;
    let kpi_gap = 12.0;
    let kpi_w = (content_w - kpi_gap * 3.0) * 0.25;
    let margin_ratio =
        if state.required_margin_epndb.is_finite() && state.required_margin_epndb > 0.0 {
            state.cumulative_margin_epndb / (state.required_margin_epndb * 1.4)
        } else {
            0.0
        };
    push_kpi_card(
        &mut cmds,
        pad,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("label_cumulative_margin"),
        &format_signed_margin(state.cumulative_margin_epndb),
        verdict_fg,
        tokens,
        Some(margin_ratio),
    );
    push_kpi_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap),
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_required_margin"),
        &format_signed_margin(state.required_margin_epndb),
        tokens.accent.primary.to_draw2d(),
        tokens,
        Some(0.71),
    );
    push_kpi_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 2.0,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_visible_runs"),
        &format!("{} {}", filtered.len(), lookup_copy("unit_items")),
        tokens.lcd.active_glow.to_draw2d(),
        tokens,
        None,
    );
    let exceed_accent = if exceeded > 0 {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    push_kpi_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 3.0,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_exceeded_runs"),
        &format!("{} {}", exceeded, lookup_copy("unit_items")),
        exceed_accent,
        tokens,
        None,
    );

    let toolbar_y = kpi_y + kpi_h + 14.0;
    let toolbar_h = 44.0;
    push_rounded(
        &mut cmds,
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
        (CertLedgerFilter::All, "filter_all"),
        (CertLedgerFilter::LateralOnly, "filter_lateral"),
        (CertLedgerFilter::FlyoverOnly, "filter_flyover"),
        (CertLedgerFilter::ApproachOnly, "filter_approach"),
    ];
    let mut fx = pad + 10.0;
    for &(filter_kind, key) in &filters {
        let active = state.filter == filter_kind;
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
        push_rounded(
            &mut cmds,
            fx,
            toolbar_y + 7.0,
            fw,
            30.0,
            6.0,
            fill,
            border,
            1.0,
        );
        push_label(
            &mut cmds,
            fx + 12.0,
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
            "action_export_report",
            118.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.strong.to_draw2d(),
            tokens.text.primary.to_draw2d(),
        ),
        (
            "action_retest",
            92.0,
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        (
            "action_approve",
            92.0,
            tokens.accent.primary.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
            tokens.text.on_accent.to_draw2d(),
        ),
    ];
    let mut ax = pad + content_w - 10.0;
    for &(key, aw, bg, border, fg) in &actions {
        ax -= aw;
        push_rounded(
            &mut cmds,
            ax,
            toolbar_y + 7.0,
            aw,
            30.0,
            6.0,
            bg,
            border,
            1.0,
        );
        push_label(
            &mut cmds,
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
        &mut cmds,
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
        &mut cmds,
        inner_x,
        table_y + 8.0,
        inner_w,
        col_header_h,
        6.0,
        tokens.surface.card.to_draw2d(),
        color_none,
        0.0,
    );
    let cols = [
        (1.5, 6.0, "col_run_id"),
        (8.0, 10.5, "col_reg_code"),
        (19.0, 12.5, "col_point_type"),
        (32.0, 9.0, "col_measured"),
        (41.5, 8.5, "col_limit"),
        (65.5, 9.0, "col_margin"),
        (75.0, 12.0, "col_verdict"),
        (88.5, 10.5, "col_audit"),
    ];
    for &(pct_x, pct_w, key) in &cols {
        push_label(
            &mut cmds,
            inner_x + cw * pct_x,
            table_y + 17.0,
            cw * pct_w,
            16.0,
            lookup_copy(key),
            12.0,
            tokens.text.secondary.to_draw2d(),
        );
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, table_y + col_header_h + 12.0),
        end: Vec2::new(inner_x + inner_w, table_y + col_header_h + 12.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let mut rows_rendered = 0usize;
    let body_top = table_y + col_header_h + 18.0;
    let body_h = (table_h - col_header_h - 28.0).max(40.0);
    if filtered.is_empty() {
        let empty_w = (inner_w * 0.5).min(460.0);
        let empty_h = 84.0;
        let empty_x = inner_x + (inner_w - empty_w) * 0.5;
        let empty_y = body_top + (body_h - empty_h) * 0.5;
        push_rounded(
            &mut cmds,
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
            &mut cmds,
            empty_x + 28.0,
            empty_y + 32.0,
            empty_w - 56.0,
            20.0,
            lookup_copy("empty_runs"),
            14.0,
            tokens.text.secondary.to_draw2d(),
        );
    } else {
        let row_h = 36.0;
        let max_by_height = ((body_h / row_h).floor() as usize).max(1);
        let max_rows = max_by_height.min(MAX_VISIBLE_CERT_ROWS);
        let budget_reserve = 12usize;
        for (idx, row) in filtered.iter().take(max_rows).enumerate() {
            if cmds.len() + 24 + budget_reserve > AIRCRAFT_NOISE_CERT_MAX_DRAW_COMMANDS {
                break;
            }
            let ry = body_top + idx as f32 * row_h;
            let selected = state.selected_run_id == Some(row.run_id);
            push_cert_row(
                &mut cmds,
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
        &mut cmds,
        pad,
        footer_y,
        content_w,
        footer_h,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let selected_text = match state.selected_run_id {
        Some(id) => format!("{}: #{}", lookup_copy("footer_selected"), id),
        None => format!(
            "{}: {}",
            lookup_copy("footer_selected"),
            lookup_copy("footer_none_selected")
        ),
    };
    push_label(
        &mut cmds,
        pad + 16.0,
        footer_y + 12.0,
        240.0,
        16.0,
        &selected_text,
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    let projected_total = cmds.len() + 1;
    let budget_status = if projected_total <= AIRCRAFT_NOISE_CERT_MAX_DRAW_COMMANDS {
        lookup_copy("status_within_budget")
    } else {
        lookup_copy("status_over_budget")
    };
    let footer_right = format!(
        "{}: {}/{} ({})",
        lookup_copy("footer_budget_label"),
        projected_total,
        AIRCRAFT_NOISE_CERT_MAX_DRAW_COMMANDS,
        budget_status
    );
    push_label(
        &mut cmds,
        pad + content_w - 280.0,
        footer_y + 12.0,
        264.0,
        16.0,
        &footer_right,
        11.0,
        tokens.text.secondary.to_draw2d(),
    );

    let total_commands = cmds.len();
    let stats = CertLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= AIRCRAFT_NOISE_CERT_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
