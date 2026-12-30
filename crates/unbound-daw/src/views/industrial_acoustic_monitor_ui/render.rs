use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_EMPTY_HINT, COPY_ENVELOPE_CARD_TITLE, COPY_FREQ_BAR_TITLE, COPY_MARKER_1X, COPY_MARKER_2X,
    COPY_MARKER_BPFI, COPY_MARKER_BPFO, COPY_MARKER_BSF, COPY_MARKER_FTF, COPY_NO_SELECTION,
    COPY_PLANT_PREFIX, COPY_SUMMARY_ALERT, COPY_SUMMARY_DANGER, COPY_SUMMARY_GOOD,
    COPY_SUMMARY_TOTAL, copy_value,
};
use super::state::{
    INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS, IndustrialMonitorViewState, MachineCardVm,
    MachineHealthBadge, MonitorRenderStats, MonitorViewport, active_machine, badge_label_zh,
    sanitize_non_negative, visible_machines,
};

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn badge_colors(
    badge: MachineHealthBadge,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match badge {
        MachineHealthBadge::Good => (
            tokens.status.success.to_draw2d(),
            tokens.status.success_soft.to_draw2d(),
        ),
        MachineHealthBadge::Acceptable => (
            tokens.accent.primary.to_draw2d(),
            tokens.accent.soft.to_draw2d(),
        ),
        MachineHealthBadge::Alert => (
            tokens.status.warning.to_draw2d(),
            tokens.status.warning_soft.to_draw2d(),
        ),
        MachineHealthBadge::Danger => (
            tokens.status.error.to_draw2d(),
            tokens.status.error_soft.to_draw2d(),
        ),
    }
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    fg: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [5.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 8.0, y + (h - 14.0) * 0.5, (w - 16.0).max(0.0), 14.0),
        label,
        10.5,
        fg,
    ));
}

fn push_machine_card(
    cmds: &mut Vec<Draw2dCommand>,
    machine: &MachineCardVm,
    is_selected: bool,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tokens: &StudioThemeTokens,
) {
    let color_none = Draw2dColor::Token(Token::NONE);
    let (badge_fg, badge_soft) = badge_colors(machine.badge, tokens);
    let card_fill = if is_selected {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let card_stroke = if is_selected {
        tokens.accent.selection_border.to_draw2d()
    } else if matches!(
        machine.badge,
        MachineHealthBadge::Alert | MachineHealthBadge::Danger
    ) {
        badge_fg
    } else {
        tokens.border.subtle.to_draw2d()
    };
    let stroke_width = if is_selected { 1.5 } else { 0.9 };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [5.0; 4],
        fill: card_fill,
        stroke: card_stroke,
        stroke_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 11.0, y + 12.0),
        radius: 3.5,
        fill: badge_fg,
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 20.0, y + 5.0, (w - 64.0).max(0.0), 14.0),
        machine.display_name.as_str(),
        10.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect((x + w - 44.0).max(x), y + 5.0, 38.0, 14.0),
        badge_label_zh(machine.badge),
        9.5,
        badge_fg,
    ));

    let rpm = sanitize_non_negative(machine.rated_rpm);
    let rms = sanitize_non_negative(machine.velocity_rms_mm_s);
    let kurtosis = sanitize_non_negative(machine.spectral_kurtosis);
    let line_one = format!("{rpm:.0}转/分  {rms:.1}毫米/秒");
    let line_two = format!("峭度{kurtosis:.1}  冲击{}", machine.impact_events);
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 8.0, y + 23.0, (w - 16.0).max(0.0), 12.0),
        line_one,
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 8.0, y + 37.0, (w - 16.0).max(0.0), 12.0),
        line_two,
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let bar_w = (w - 16.0).max(0.0);
    let bar_y = (y + h - 9.0).max(y + 49.0);
    let ratio = (kurtosis / 12.0).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x + 8.0, bar_y, bar_w, 4.0),
        radii: [2.0; 4],
        fill: badge_soft,
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x + 8.0, bar_y, bar_w * ratio, 4.0),
        radii: [2.0; 4],
        fill: badge_fg,
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

pub fn render_industrial_monitor_view(
    state: &IndustrialMonitorViewState,
    viewport: MonitorViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, MonitorRenderStats) {
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        return (
            Vec::new(),
            MonitorRenderStats {
                total_commands: 0,
                cards_rendered: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme);
    let color_none = Draw2dColor::Token(Token::NONE);
    let color_canvas = tokens.surface.canvas.to_draw2d();
    let color_panel = tokens.surface.panel.to_draw2d();
    let color_card = tokens.surface.card.to_draw2d();
    let color_overlay = tokens.surface.overlay.to_draw2d();
    let color_border = tokens.border.subtle.to_draw2d();
    let color_border_strong = tokens.border.strong.to_draw2d();
    let color_divider = tokens.border.divider.to_draw2d();
    let color_text_primary = tokens.text.primary.to_draw2d();
    let color_text_secondary = tokens.text.secondary.to_draw2d();
    let color_on_accent = tokens.text.on_accent.to_draw2d();
    let color_accent = tokens.accent.primary.to_draw2d();
    let color_accent_soft = tokens.accent.soft.to_draw2d();
    let color_success = tokens.status.success.to_draw2d();
    let color_warning = tokens.status.warning.to_draw2d();
    let color_error = tokens.status.error.to_draw2d();
    let color_lcd_bg = tokens.lcd.background.to_draw2d();
    let color_lcd_digits = tokens.lcd.primary_digits.to_draw2d();

    let visible = visible_machines(state);
    let focused = active_machine(state, &visible);

    let mut total_good = 0_usize;
    let mut total_alert = 0_usize;
    let mut total_danger = 0_usize;
    for machine in &state.machines {
        match machine.badge {
            MachineHealthBadge::Good | MachineHealthBadge::Acceptable => total_good += 1,
            MachineHealthBadge::Alert => total_alert += 1,
            MachineHealthBadge::Danger => total_danger += 1,
        }
    }

    let pad = 12.0_f32;
    let inner_w = (viewport.width - pad * 2.0).max(0.0);
    let mut cmds = Vec::with_capacity(64 + visible.len() * 8);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(0.0, 0.0, viewport.width, viewport.height),
        radii: [8.0; 4],
        fill: color_canvas,
        stroke: color_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_h = 46.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 7.0, inner_w * 0.50, 18.0),
        copy_value("panel_title"),
        14.0,
        color_text_primary,
    ));
    let plant_meta = format!("{}：{}", COPY_PLANT_PREFIX, state.plant_name);
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 26.0, inner_w * 0.50, 14.0),
        plant_meta,
        10.0,
        color_text_secondary,
    ));

    let filter_w = 82.0_f32;
    let filter_h = 24.0_f32;
    let filter_y = pad + 11.0;
    let alert_filter_x = (pad + inner_w - filter_w - 10.0).max(pad + 12.0);
    let all_filter_x = (alert_filter_x - filter_w - 6.0).max(pad + 12.0);
    push_pill(
        &mut cmds,
        all_filter_x,
        filter_y,
        filter_w,
        filter_h,
        copy_value("filter_all"),
        if !state.show_alerts_only {
            color_accent
        } else {
            color_card
        },
        if !state.show_alerts_only {
            color_accent
        } else {
            color_border
        },
        if !state.show_alerts_only {
            color_on_accent
        } else {
            color_text_secondary
        },
    );
    push_pill(
        &mut cmds,
        alert_filter_x,
        filter_y,
        filter_w,
        filter_h,
        copy_value("filter_alert"),
        if state.show_alerts_only {
            color_warning
        } else {
            color_card
        },
        if state.show_alerts_only {
            color_warning
        } else {
            color_border
        },
        if state.show_alerts_only {
            color_on_accent
        } else {
            color_text_secondary
        },
    );

    let nav_y = pad + header_h + 8.0;
    let nav_h = 26.0_f32;
    let tab_w = 112.0_f32;
    push_pill(
        &mut cmds,
        pad,
        nav_y,
        tab_w,
        nav_h,
        copy_value("tab_fleet"),
        color_accent_soft,
        color_accent,
        color_accent,
    );
    push_pill(
        &mut cmds,
        pad + tab_w + 8.0,
        nav_y,
        tab_w,
        nav_h,
        copy_value("tab_envelope"),
        color_card,
        color_border,
        color_text_secondary,
    );

    let kpi_y = nav_y + nav_h + 8.0;
    let kpi_h = 34.0_f32;
    let kpi_gap = 8.0_f32;
    let kpi_w = ((inner_w - kpi_gap * 3.0) / 4.0).max(0.0);
    let kpis = [
        (COPY_SUMMARY_TOTAL, state.machines.len(), color_text_primary),
        (COPY_SUMMARY_GOOD, total_good, color_success),
        (COPY_SUMMARY_ALERT, total_alert, color_warning),
        (COPY_SUMMARY_DANGER, total_danger, color_error),
    ];
    for (idx, (label, count, accent)) in kpis.into_iter().enumerate() {
        let kx = pad + (kpi_w + kpi_gap) * (idx as f32);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(kx, kpi_y, kpi_w, kpi_h),
            radii: [5.0; 4],
            fill: color_panel,
            stroke: color_border,
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(kx + 10.0, kpi_y + 9.0, (kpi_w - 58.0).max(0.0), 15.0),
            label,
            10.5,
            color_text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect((kx + kpi_w - 46.0).max(kx), kpi_y + 8.0, 38.0, 16.0),
            format!("{count}"),
            12.0,
            accent,
        ));
    }

    let diag_y = kpi_y + kpi_h + 8.0;
    let diag_h = 74.0_f32;
    let diag_gap = 10.0_f32;
    let left_w = ((inner_w - diag_gap) * 0.58).max(0.0);
    let right_w = (inner_w - diag_gap - left_w).max(0.0);
    let right_x = pad + left_w + diag_gap;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, diag_y, left_w, diag_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 10.0, diag_y + 7.0, (left_w - 20.0).max(0.0), 15.0),
        COPY_FREQ_BAR_TITLE,
        11.0,
        color_text_primary,
    ));

    let bar_x = pad + 12.0;
    let bar_w = (left_w - 24.0).max(20.0);
    let bar_y = diag_y + 42.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(bar_x, bar_y),
        end: Vec2::new(bar_x + bar_w, bar_y),
        color: color_border_strong,
        width: 1.5,
        opacity: 1.0,
    });

    if let Some(machine) = focused {
        let rpm = sanitize_non_negative(machine.rated_rpm);
        let shaft_hz = rpm / 60.0;
        let rpm_summary = format!(
            "{}：{:.0}转/分 ({:.1}赫兹)",
            copy_value("label_rpm"),
            rpm,
            shaft_hz
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(pad + 10.0, diag_y + 23.0, (left_w - 20.0).max(0.0), 13.0),
            rpm_summary,
            9.5,
            color_lcd_digits,
        ));

        let markers = [
            (0.08_f32, COPY_MARKER_FTF, color_text_secondary),
            (0.22_f32, COPY_MARKER_1X, color_accent),
            (0.38_f32, COPY_MARKER_2X, color_accent),
            (0.56_f32, COPY_MARKER_BSF, color_success),
            (0.74_f32, COPY_MARKER_BPFO, color_warning),
            (0.90_f32, COPY_MARKER_BPFI, color_error),
        ];
        for (pos, label, color) in markers {
            let mx = bar_x + bar_w * pos;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(mx, bar_y - 6.0),
                end: Vec2::new(mx, bar_y + 6.0),
                color,
                width: 1.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                clamped_rect((mx - 18.0).max(pad + 4.0), bar_y + 9.0, 42.0, 12.0),
                label,
                8.5,
                color,
            ));
        }
    } else {
        cmds.push(Draw2dCommand::text(
            clamped_rect(pad + 10.0, diag_y + 25.0, (left_w - 20.0).max(0.0), 14.0),
            COPY_NO_SELECTION,
            10.0,
            color_text_secondary,
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(right_x, diag_y, right_w, diag_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            right_x + 10.0,
            diag_y + 7.0,
            (right_w - 20.0).max(0.0),
            15.0,
        ),
        COPY_ENVELOPE_CARD_TITLE,
        11.0,
        color_text_primary,
    ));

    if let Some(machine) = focused {
        let (badge_fg, _) = badge_colors(machine.badge, &tokens);
        let rms = sanitize_non_negative(machine.velocity_rms_mm_s);
        let crest = sanitize_non_negative(machine.crest_factor);
        let kurtosis = sanitize_non_negative(machine.spectral_kurtosis);
        let metrics_line = format!(
            "{} {:.2}  {} {:.2}  {} {:.2}  {} {}",
            copy_value("metric_rms"),
            rms,
            copy_value("metric_crest"),
            crest,
            copy_value("metric_kurtosis"),
            kurtosis,
            copy_value("metric_impacts"),
            machine.impact_events
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(
                right_x + 10.0,
                diag_y + 26.0,
                (right_w - 20.0).max(0.0),
                20.0,
            ),
            radii: [4.0; 4],
            fill: color_lcd_bg,
            stroke: color_divider,
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                right_x + 16.0,
                diag_y + 29.0,
                (right_w - 32.0).max(0.0),
                14.0,
            ),
            metrics_line,
            9.5,
            color_lcd_digits,
        ));
        let k_track_w = (right_w - 20.0).max(0.0);
        let k_ratio = (kurtosis / 12.0).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(right_x + 10.0, diag_y + 54.0, k_track_w, 7.0),
            radii: [3.0; 4],
            fill: color_overlay,
            stroke: color_none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(right_x + 10.0, diag_y + 54.0, k_track_w * k_ratio, 7.0),
            radii: [3.0; 4],
            fill: badge_fg,
            stroke: color_none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    } else {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                right_x + 10.0,
                diag_y + 30.0,
                (right_w - 20.0).max(0.0),
                16.0,
            ),
            copy_value("empty_fleet"),
            10.5,
            color_text_secondary,
        ));
    }

    let grid_y = diag_y + diag_h + 10.0;
    let grid_h = (viewport.height - grid_y - pad).max(0.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, grid_y, inner_w, grid_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if visible.is_empty() {
        cmds.push(Draw2dCommand::text(
            clamped_rect(pad + 18.0, grid_y + 24.0, (inner_w - 36.0).max(0.0), 18.0),
            copy_value("empty_fleet"),
            12.5,
            color_text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            clamped_rect(pad + 18.0, grid_y + 48.0, (inner_w - 36.0).max(0.0), 15.0),
            COPY_EMPTY_HINT,
            10.5,
            color_text_secondary,
        ));
    } else {
        let cols = if inner_w >= 1120.0 {
            8_usize
        } else if inner_w >= 860.0 {
            6_usize
        } else if inner_w >= 580.0 {
            4_usize
        } else {
            2_usize
        };
        let card_gap = 6.0_f32;
        let card_pad = 8.0_f32;
        let card_w =
            ((inner_w - card_pad * 2.0 - card_gap * ((cols - 1) as f32)) / (cols as f32)).max(40.0);
        let card_h = 60.0_f32;
        for (idx, machine) in visible.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let cx = pad + card_pad + (col as f32) * (card_w + card_gap);
            let cy = grid_y + card_pad + (row as f32) * (card_h + card_gap);
            let is_selected = state.selected_asset_id.as_deref() == Some(machine.asset_id.as_str());
            push_machine_card(
                &mut cmds,
                machine,
                is_selected,
                cx,
                cy,
                card_w,
                card_h,
                &tokens,
            );
        }
    }

    let total_commands = cmds.len();
    let within_budget = total_commands <= INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS;
    cmds.truncate(INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS);
    let stats = MonitorRenderStats {
        total_commands,
        cards_rendered: visible.len(),
        within_budget,
    };
    (cmds, stats)
}
