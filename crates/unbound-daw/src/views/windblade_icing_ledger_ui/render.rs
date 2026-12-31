use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::lookup_copy;
use super::state::{
    ErosionStageVm, IcingLedgerFilter, IcingSeverityVm, MAX_VISIBLE_LEDGER_ROWS, PowerCurveBinVm,
    W5_MAX_DRAW2D_COMMANDS, WindbladeIcingLedgerViewState, WindbladeLedgerRenderStats,
    WindbladeLedgerRowVm, WindbladeLedgerViewport,
};

pub fn build_transparent_fill() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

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
    let transparent = build_transparent_fill();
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
        (w - 26.0).max(0.0),
        16.0,
        label,
        11.0,
        fg,
    );
}

fn format_f32_1(val: f32) -> String {
    if val.is_finite() {
        format!("{:.1}", val)
    } else {
        String::from("--")
    }
}

fn format_f32_2(val: f32) -> String {
    if val.is_finite() {
        format!("{:.2}", val)
    } else {
        String::from("--")
    }
}

fn severity_colors(
    severity: IcingSeverityVm,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match severity {
        IcingSeverityVm::Clear => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        IcingSeverityVm::LightRime => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        IcingSeverityVm::ModerateGlaze => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        IcingSeverityVm::SevereShutdown => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    }
}

fn erosion_color(stage: ErosionStageVm, tokens: &StudioThemeTokens) -> Draw2dColor {
    match stage {
        ErosionStageVm::Nominal => tokens.status.success.to_draw2d(),
        ErosionStageVm::EarlyPitting => tokens.accent.primary.to_draw2d(),
        ErosionStageVm::ModerateDelamination => tokens.status.warning.to_draw2d(),
        ErosionStageVm::CriticalRepair => tokens.status.error.to_draw2d(),
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WindbladeIcingLedgerViewState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tokens: &StudioThemeTokens,
) {
    push_rounded(
        cmds,
        x,
        y,
        w,
        h,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_label(
        cmds,
        x + 18.0,
        y + 10.0,
        420.0,
        24.0,
        lookup_copy("title_ledger"),
        18.0,
        tokens.text.primary.to_draw2d(),
    );
    let subtitle = format!("{} · {}", state.farm_name_zh, state.turbine_id);
    push_label(
        cmds,
        x + 18.0,
        y + 36.0,
        420.0,
        18.0,
        &subtitle,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );

    let (gate_fg, gate_bg, gate_key) = if state.active_gate_locked {
        (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
            "gate_locked",
        )
    } else {
        (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
            "gate_open",
        )
    };
    let export_w = 112.0;
    let verify_w = 122.0;
    let gate_w = 164.0;
    let btn_y = y + 15.0;
    let btn_h = 30.0;
    let export_x = x + w - export_w - 16.0;
    let verify_x = export_x - verify_w - 10.0;
    let gate_x = verify_x - gate_w - 12.0;

    push_badge(
        cmds,
        gate_x,
        btn_y,
        gate_w,
        btn_h,
        lookup_copy(gate_key),
        gate_bg,
        gate_fg,
        gate_fg,
    );

    push_rounded(
        cmds,
        verify_x,
        btn_y,
        verify_w,
        btn_h,
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    push_label(
        cmds,
        verify_x + 12.0,
        btn_y + 7.0,
        verify_w - 24.0,
        16.0,
        lookup_copy("action_verify_sum"),
        12.0,
        tokens.text.primary.to_draw2d(),
    );

    push_rounded(
        cmds,
        export_x,
        btn_y,
        export_w,
        btn_h,
        6.0,
        tokens.accent.primary.to_draw2d(),
        build_transparent_fill(),
        0.0,
    );
    push_label(
        cmds,
        export_x + 14.0,
        btn_y + 7.0,
        export_w - 28.0,
        16.0,
        lookup_copy("action_export_ledger"),
        12.0,
        tokens.text.on_accent.to_draw2d(),
    );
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
    let transparent = build_transparent_fill();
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
        (h - 24.0).max(8.0),
        2.0,
        accent,
        transparent,
        0.0,
    );
    push_label(
        cmds,
        x + 26.0,
        y + 10.0,
        (w - 38.0).max(0.0),
        18.0,
        title,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_label(
        cmds,
        x + 26.0,
        y + 32.0,
        (w - 38.0).max(0.0),
        26.0,
        value,
        19.0,
        tokens.text.primary.to_draw2d(),
    );
    if let Some(ratio) = progress_ratio {
        let clamped = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar_x = x + 26.0;
        let bar_y = y + h - 15.0;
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

fn push_power_curve_panel(
    cmds: &mut Vec<Draw2dCommand>,
    bins: &[PowerCurveBinVm],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tokens: &StudioThemeTokens,
) {
    let transparent = build_transparent_fill();
    push_rounded(
        cmds,
        x,
        y,
        w,
        h,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_label(
        cmds,
        x + 16.0,
        y + 12.0,
        320.0,
        20.0,
        lookup_copy("section_scada"),
        14.0,
        tokens.text.primary.to_draw2d(),
    );

    let legend_y = y + 14.0;
    let legend_x = x + w - 252.0;
    push_rounded(
        cmds,
        legend_x,
        legend_y + 4.0,
        10.0,
        10.0,
        2.0,
        tokens.border.strong.to_draw2d(),
        transparent,
        0.0,
    );
    push_label(
        cmds,
        legend_x + 14.0,
        legend_y,
        66.0,
        16.0,
        lookup_copy("chart_ref_power"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_rounded(
        cmds,
        legend_x + 84.0,
        legend_y + 4.0,
        10.0,
        10.0,
        2.0,
        tokens.accent.primary.to_draw2d(),
        transparent,
        0.0,
    );
    push_label(
        cmds,
        legend_x + 98.0,
        legend_y,
        66.0,
        16.0,
        lookup_copy("chart_actual_power"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    push_rounded(
        cmds,
        legend_x + 168.0,
        legend_y + 4.0,
        10.0,
        10.0,
        2.0,
        tokens.status.error.to_draw2d(),
        transparent,
        0.0,
    );
    push_label(
        cmds,
        legend_x + 182.0,
        legend_y,
        66.0,
        16.0,
        lookup_copy("chart_deficit_band"),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );

    let chart_x = x + 18.0;
    let chart_y = y + 42.0;
    let chart_w = (w - 36.0).max(40.0);
    let chart_h = (h - 70.0).max(40.0);
    push_rounded(
        cmds,
        chart_x,
        chart_y,
        chart_w,
        chart_h,
        6.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        tokens.border.divider.to_draw2d(),
        1.0,
    );

    let visible_bins = bins.len().min(10);
    if visible_bins == 0 {
        return;
    }
    let mut max_kw: f32 = 100.0;
    for bin in bins.iter().take(visible_bins) {
        if bin.reference_power_kw.is_finite() && bin.reference_power_kw > max_kw {
            max_kw = bin.reference_power_kw;
        }
        if bin.actual_power_kw.is_finite() && bin.actual_power_kw > max_kw {
            max_kw = bin.actual_power_kw;
        }
    }

    let slot_w = chart_w / (visible_bins as f32);
    let bar_w = (slot_w * 0.56).clamp(12.0, 42.0);
    let inner_bottom = chart_y + chart_h - 6.0;
    let usable_h = (chart_h - 14.0).max(12.0);

    for (idx, bin) in bins.iter().take(visible_bins).enumerate() {
        let bx = chart_x + (idx as f32) * slot_w + (slot_w - bar_w) * 0.5;
        let ref_ratio = (bin.reference_power_kw.max(0.0) / max_kw).clamp(0.0, 1.0);
        let act_ratio = (bin.actual_power_kw.max(0.0) / max_kw).clamp(0.0, 1.0);
        let ref_h = usable_h * ref_ratio;
        let act_h = usable_h * act_ratio;

        push_rounded(
            cmds,
            bx,
            inner_bottom - ref_h,
            bar_w,
            ref_h.max(2.0),
            3.0,
            tokens.border.strong.to_draw2d(),
            transparent,
            0.0,
        );
        if ref_h > act_h + 1.0 {
            let def_color = if bin.deficit_ratio() >= 0.25 {
                tokens.status.error.to_draw2d()
            } else {
                tokens.status.warning.to_draw2d()
            };
            push_rounded(
                cmds,
                bx,
                inner_bottom - ref_h,
                bar_w,
                (ref_h - act_h).max(2.0),
                3.0,
                def_color,
                transparent,
                0.0,
            );
        }
        push_rounded(
            cmds,
            bx,
            inner_bottom - act_h,
            bar_w,
            act_h.max(2.0),
            3.0,
            tokens.accent.primary.to_draw2d(),
            transparent,
            0.0,
        );
        let bin_label = format!("{}", bin.wind_speed_bin_ms);
        push_label(
            cmds,
            bx,
            chart_y + chart_h + 4.0,
            bar_w,
            16.0,
            &bin_label,
            11.0,
            tokens.text.secondary.to_draw2d(),
        );
    }
}

fn push_distribution_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WindbladeIcingLedgerViewState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tokens: &StudioThemeTokens,
) {
    let transparent = build_transparent_fill();
    push_rounded(
        cmds,
        x,
        y,
        w,
        h,
        10.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_label(
        cmds,
        x + 16.0,
        y + 12.0,
        (w - 32.0).max(0.0),
        20.0,
        lookup_copy("panel_severity_dist"),
        14.0,
        tokens.text.primary.to_draw2d(),
    );

    let icing_counts = state.icing_counts();
    let total = state.rows.len().max(1) as f32;
    let severities = [
        IcingSeverityVm::Clear,
        IcingSeverityVm::LightRime,
        IcingSeverityVm::ModerateGlaze,
        IcingSeverityVm::SevereShutdown,
    ];
    let bar_start_x = x + 114.0;
    let bar_max_w = (w - 170.0).max(40.0);

    for (idx, severity) in severities.iter().enumerate() {
        let row_y = y + 42.0 + (idx as f32) * 24.0;
        let (fg, _bg) = severity_colors(*severity, tokens);
        push_label(
            cmds,
            x + 16.0,
            row_y,
            92.0,
            16.0,
            lookup_copy(severity.copy_key()),
            11.0,
            tokens.text.secondary.to_draw2d(),
        );
        push_rounded(
            cmds,
            bar_start_x,
            row_y + 4.0,
            bar_max_w,
            8.0,
            4.0,
            tokens.acoustic_meter.track_bg.to_draw2d(),
            transparent,
            0.0,
        );
        let ratio = (icing_counts[idx] as f32 / total).clamp(0.0, 1.0);
        push_rounded(
            cmds,
            bar_start_x,
            row_y + 4.0,
            (bar_max_w * ratio).max(if icing_counts[idx] > 0 { 6.0 } else { 0.0 }),
            8.0,
            4.0,
            fg,
            transparent,
            0.0,
        );
        let count_text = format!("{}{}", icing_counts[idx], lookup_copy("unit_items"));
        push_label(
            cmds,
            bar_start_x + bar_max_w + 8.0,
            row_y,
            42.0,
            16.0,
            &count_text,
            11.0,
            tokens.text.primary.to_draw2d(),
        );
    }

    let erosion_counts = state.erosion_counts();
    let stages = [
        ErosionStageVm::Nominal,
        ErosionStageVm::EarlyPitting,
        ErosionStageVm::ModerateDelamination,
        ErosionStageVm::CriticalRepair,
    ];
    let chip_gap = 8.0;
    let chip_w = ((w - 32.0 - chip_gap * 3.0) / 4.0).max(40.0);
    let chip_y = y + h - 38.0;
    for (idx, stage) in stages.iter().enumerate() {
        let cx = x + 16.0 + (idx as f32) * (chip_w + chip_gap);
        let color = erosion_color(*stage, tokens);
        push_rounded(
            cmds,
            cx,
            chip_y,
            chip_w,
            24.0,
            5.0,
            tokens.surface.card.to_draw2d(),
            color,
            1.0,
        );
        let text = format!("{} {}", lookup_copy(stage.copy_key()), erosion_counts[idx]);
        push_label(
            cmds,
            cx + 6.0,
            chip_y + 4.0,
            (chip_w - 12.0).max(0.0),
            16.0,
            &text,
            10.0,
            tokens.text.primary.to_draw2d(),
        );
    }
}

fn push_filter_toolbar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WindbladeIcingLedgerViewState,
    visible_count: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tokens: &StudioThemeTokens,
) {
    push_rounded(
        cmds,
        x,
        y,
        w,
        h,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let filters = [
        (IcingLedgerFilter::All, "filter_all"),
        (IcingLedgerFilter::GateLockedOnly, "filter_gate_locked"),
        (IcingLedgerFilter::IcingAlertOnly, "filter_icing_alert"),
        (IcingLedgerFilter::ErosionAlertOnly, "filter_erosion_alert"),
    ];
    let mut cursor_x = x + 12.0;
    for (filter_id, key) in filters {
        let active = state.filter == filter_id;
        let pill_w = 96.0;
        let bg = if active {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let border = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        };
        let fg = if active {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        push_rounded(
            cmds,
            cursor_x,
            y + 6.0,
            pill_w,
            h - 12.0,
            5.0,
            bg,
            border,
            1.0,
        );
        push_label(
            cmds,
            cursor_x + 12.0,
            y + 11.0,
            pill_w - 24.0,
            16.0,
            lookup_copy(key),
            12.0,
            fg,
        );
        cursor_x += pill_w + 8.0;
    }

    let summary = format!(
        "{}：{}{}",
        lookup_copy("section_ice_throw"),
        visible_count,
        lookup_copy("unit_items")
    );
    push_label(
        cmds,
        x + w - 220.0,
        y + 11.0,
        204.0,
        16.0,
        &summary,
        12.0,
        tokens.text.secondary.to_draw2d(),
    );
}

fn push_ledger_row(
    cmds: &mut Vec<Draw2dCommand>,
    row: &WindbladeLedgerRowVm,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    selected: bool,
    zebra: bool,
    tokens: &StudioThemeTokens,
) {
    let transparent = build_transparent_fill();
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

    if selected || row.ice_throw_gate_locked {
        let strip_color = if row.ice_throw_gate_locked {
            tokens.status.error.to_draw2d()
        } else {
            tokens.accent.primary.to_draw2d()
        };
        push_rounded(
            cmds,
            x + 2.0,
            y + 4.0,
            3.0,
            (h - 10.0).max(4.0),
            1.5,
            strip_color,
            transparent,
            0.0,
        );
    }

    let text_primary = tokens.text.primary.to_draw2d();
    let text_secondary = tokens.text.secondary.to_draw2d();
    let text_y = y + (h - 16.0) * 0.5;
    let col_w = w / 9.0;

    let id_text = format!("#{}", row.entry_id);
    push_label(
        cmds,
        x + 12.0,
        text_y,
        col_w - 14.0,
        16.0,
        &id_text,
        12.0,
        text_primary,
    );
    push_label(
        cmds,
        x + col_w,
        text_y,
        col_w - 8.0,
        16.0,
        &row.timestamp_label,
        12.0,
        text_secondary,
    );
    let wind_text = format!(
        "{} {}",
        format_f32_1(row.wind_speed_ms),
        lookup_copy("unit_wind_ms")
    );
    push_label(
        cmds,
        x + col_w * 2.0,
        text_y,
        col_w - 8.0,
        16.0,
        &wind_text,
        12.0,
        text_primary,
    );
    let temp_text = format!(
        "{} {}",
        format_f32_1(row.ambient_temp_c),
        lookup_copy("unit_temp_c")
    );
    push_label(
        cmds,
        x + col_w * 3.0,
        text_y,
        col_w - 8.0,
        16.0,
        &temp_text,
        12.0,
        text_secondary,
    );
    let deficit_text = format!("{}%", format_f32_1(row.power_deficit_pct));
    push_label(
        cmds,
        x + col_w * 4.0,
        text_y,
        col_w - 8.0,
        16.0,
        &deficit_text,
        12.0,
        text_primary,
    );
    let idx_text = format_f32_2(row.acoustic_icing_index);
    push_label(
        cmds,
        x + col_w * 5.0,
        text_y,
        col_w - 8.0,
        16.0,
        &idx_text,
        12.0,
        text_primary,
    );

    let (sev_fg, sev_bg) = severity_colors(row.icing_severity, tokens);
    push_rounded(
        cmds,
        x + col_w * 6.0,
        y + 4.0,
        (col_w - 14.0).max(40.0),
        (h - 10.0).max(16.0),
        4.0,
        sev_bg,
        sev_fg,
        1.0,
    );
    push_label(
        cmds,
        x + col_w * 6.0 + 8.0,
        text_y,
        (col_w - 26.0).max(20.0),
        16.0,
        lookup_copy(row.icing_severity.copy_key()),
        11.0,
        sev_fg,
    );

    push_label(
        cmds,
        x + col_w * 7.0,
        text_y,
        col_w - 8.0,
        16.0,
        lookup_copy(row.erosion_stage.copy_key()),
        11.0,
        erosion_color(row.erosion_stage, tokens),
    );

    let (gate_fg, gate_key) = if row.ice_throw_gate_locked {
        (tokens.status.error.to_draw2d(), "gate_locked")
    } else {
        (tokens.status.success.to_draw2d(), "gate_open")
    };
    push_label(
        cmds,
        x + col_w * 8.0,
        text_y,
        col_w - 8.0,
        16.0,
        lookup_copy(gate_key),
        11.0,
        gate_fg,
    );
}

pub fn render_windblade_icing_ledger_view(
    state: &WindbladeIcingLedgerViewState,
    viewport: WindbladeLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, WindbladeLedgerRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let mut cmds = Vec::with_capacity(384);
    if !viewport.is_valid() {
        return (
            cmds,
            WindbladeLedgerRenderStats {
                total_commands: 0,
                rows_rendered: 0,
                within_budget: true,
                gate_locked_visual_active: state.active_gate_locked,
            },
        );
    }

    let w = viewport.width;
    let h = viewport.height;
    let pad = 16.0;
    let content_w = (w - pad * 2.0).max(320.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(0.0, 0.0, w, h),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: build_transparent_fill(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, pad, pad, content_w, 60.0, tokens);

    let kpi_y = pad + 72.0;
    let kpi_h = 80.0;
    let kpi_gap = 12.0;
    let kpi_w = (content_w - kpi_gap * 3.0) / 4.0;
    let filtered = state.filtered_rows();
    let locked_count = state.locked_row_count();

    let gate_val = if state.active_gate_locked {
        lookup_copy("gate_locked")
    } else {
        lookup_copy("gate_open")
    };
    let gate_accent = if state.active_gate_locked {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    push_kpi_card(
        &mut cmds,
        pad,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_gate_title"),
        gate_val,
        gate_accent,
        tokens,
        Some(if state.active_gate_locked { 1.0 } else { 0.15 }),
    );

    let deficit_val = format!("{}%", format_f32_1(state.avg_power_deficit_pct));
    push_kpi_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap),
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_deficit_title"),
        &deficit_val,
        tokens.status.warning.to_draw2d(),
        tokens,
        Some((state.avg_power_deficit_pct / 60.0).clamp(0.0, 1.0)),
    );

    let peak_val = format_f32_2(state.peak_icing_index);
    push_kpi_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 2.0,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_icing_peak_title"),
        &peak_val,
        tokens.accent.primary.to_draw2d(),
        tokens,
        Some(state.peak_icing_index.clamp(0.0, 1.0)),
    );

    let alert_val = format!(
        "{} / {}{}",
        locked_count,
        filtered.len(),
        lookup_copy("unit_items")
    );
    push_kpi_card(
        &mut cmds,
        pad + (kpi_w + kpi_gap) * 3.0,
        kpi_y,
        kpi_w,
        kpi_h,
        lookup_copy("kpi_alert_count_title"),
        &alert_val,
        if locked_count > 0 {
            tokens.status.error.to_draw2d()
        } else {
            tokens.status.success.to_draw2d()
        },
        tokens,
        Some(if filtered.is_empty() {
            0.0
        } else {
            (locked_count as f32 / filtered.len() as f32).clamp(0.0, 1.0)
        }),
    );

    let mid_y = kpi_y + kpi_h + 12.0;
    let mid_h = 184.0;
    let left_w = (content_w - 12.0) * 0.60;
    let right_w = content_w - 12.0 - left_w;
    push_power_curve_panel(
        &mut cmds,
        &state.power_curve_bins,
        pad,
        mid_y,
        left_w,
        mid_h,
        tokens,
    );
    push_distribution_panel(
        &mut cmds,
        state,
        pad + left_w + 12.0,
        mid_y,
        right_w,
        mid_h,
        tokens,
    );

    let toolbar_y = mid_y + mid_h + 12.0;
    let toolbar_h = 38.0;
    push_filter_toolbar(
        &mut cmds,
        state,
        filtered.len(),
        pad,
        toolbar_y,
        content_w,
        toolbar_h,
        tokens,
    );

    let footer_h = 30.0;
    let table_y = toolbar_y + toolbar_h + 10.0;
    let table_h = (h - table_y - footer_h - pad - 8.0).max(96.0);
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

    let header_h = 30.0;
    let col_keys = [
        "col_entry_id",
        "col_timestamp",
        "col_wind_speed",
        "col_ambient_temp",
        "col_power_deficit",
        "col_icing_index",
        "col_icing_severity",
        "col_erosion_stage",
        "col_ice_gate",
    ];
    let col_w = (content_w - 16.0) / 9.0;
    for (idx, key) in col_keys.iter().enumerate() {
        push_label(
            &mut cmds,
            pad + 12.0 + (idx as f32) * col_w,
            table_y + 7.0,
            (col_w - 8.0).max(20.0),
            16.0,
            lookup_copy(key),
            11.0,
            tokens.text.secondary.to_draw2d(),
        );
    }

    let row_h = 32.0;
    let body_y = table_y + header_h + 4.0;
    let body_h = (table_h - header_h - 12.0).max(row_h);
    let max_fit_rows = ((body_h / row_h).floor() as usize).clamp(1, MAX_VISIBLE_LEDGER_ROWS);

    let mut rows_rendered = 0usize;
    if filtered.is_empty() {
        let empty_w = (content_w * 0.5).clamp(260.0, 480.0);
        let empty_x = pad + (content_w - empty_w) * 0.5;
        let empty_y = body_y + (body_h - 44.0).max(0.0) * 0.5;
        push_rounded(
            &mut cmds,
            empty_x,
            empty_y,
            empty_w,
            44.0,
            8.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        push_label(
            &mut cmds,
            empty_x + 24.0,
            empty_y + 13.0,
            empty_w - 48.0,
            18.0,
            lookup_copy("empty_entries"),
            13.0,
            tokens.text.secondary.to_draw2d(),
        );
    } else {
        for (idx, row) in filtered.iter().take(max_fit_rows).enumerate() {
            let ry = body_y + (idx as f32) * row_h;
            let selected = state.selected_entry_id == Some(row.entry_id);
            push_ledger_row(
                &mut cmds,
                row,
                pad + 8.0,
                ry,
                content_w - 16.0,
                row_h,
                selected,
                idx % 2 == 1,
                tokens,
            );
            rows_rendered = rows_rendered.saturating_add(1);
        }
    }

    let footer_y = table_y + table_h + 8.0;
    push_rounded(
        &mut cmds,
        pad,
        footer_y,
        content_w,
        footer_h,
        6.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let selected_text = match state.selected_entry_id {
        Some(id) => format!("{}：#{}", lookup_copy("footer_selected"), id),
        None => format!(
            "{}：{}",
            lookup_copy("footer_selected"),
            lookup_copy("footer_none_selected")
        ),
    };
    push_label(
        &mut cmds,
        pad + 14.0,
        footer_y + 7.0,
        240.0,
        16.0,
        &selected_text,
        11.0,
        tokens.text.secondary.to_draw2d(),
    );

    let checksum_label = if state.checksum_valid {
        format!(
            "{} {}",
            lookup_copy("footer_checksum_ok"),
            state.checksum_hex
        )
    } else {
        format!(
            "{} {}",
            lookup_copy("footer_checksum_bad"),
            state.checksum_hex
        )
    };
    push_label(
        &mut cmds,
        pad + 270.0,
        footer_y + 7.0,
        360.0,
        16.0,
        &checksum_label,
        11.0,
        if state.checksum_valid {
            tokens.status.success.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        },
    );

    let projected_total = cmds.len().saturating_add(1);
    let within_budget = projected_total <= W5_MAX_DRAW2D_COMMANDS;
    let budget_status = if within_budget {
        lookup_copy("status_within_budget")
    } else {
        lookup_copy("status_over_budget")
    };
    let budget_text = format!(
        "{}：{}/{}（{}）",
        lookup_copy("footer_budget_label"),
        projected_total,
        W5_MAX_DRAW2D_COMMANDS,
        budget_status
    );
    push_label(
        &mut cmds,
        pad + content_w - 280.0,
        footer_y + 7.0,
        266.0,
        16.0,
        &budget_text,
        11.0,
        if within_budget {
            tokens.text.secondary.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        },
    );

    let total_commands = cmds.len();
    let stats = WindbladeLedgerRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= W5_MAX_DRAW2D_COMMANDS,
        gate_locked_visual_active: state.active_gate_locked,
    };
    (cmds, stats)
}
