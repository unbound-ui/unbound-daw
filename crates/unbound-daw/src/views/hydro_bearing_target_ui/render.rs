use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_COL_BEARING, COPY_COL_EXCESS, COPY_COL_ID, COPY_COL_MOTION, COPY_COL_NAME, COPY_COL_RANGE,
    COPY_COL_STATUS, COPY_COL_VELOCITY, COPY_DB_UNIT, COPY_DEG_UNIT, COPY_DETECTED_COUNT,
    COPY_EMPTY_SECTORS, COPY_EXPORT_READY, COPY_M_UNIT, COPY_MARGIN_SUMMARY, COPY_MISSION_PREFIX,
    COPY_MPS_UNIT, COPY_PEAK_MARGIN, COPY_SECTOR_COUNT, COPY_WEAK_COUNT, copy_value,
};
use super::state::{
    BearingTargetRenderStats, BearingTargetViewport, HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS,
    HydroBearingTargetViewState, MAX_VISIBLE_BEARING_SECTORS, MAX_VISIBLE_TARGET_ROWS,
};

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn sanitize_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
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
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [5.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 10.0, y + h * 0.5),
        radius: 3.0,
        fill: fg,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 18.0, y + (h - 14.0) * 0.5, (w - 22.0).max(0.0), 14.0),
        label,
        10.5,
        fg,
    ));
}

pub fn render_hydro_bearing_target_view(
    state: &HydroBearingTargetViewState,
    viewport: BearingTargetViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, BearingTargetRenderStats) {
    if !viewport.width.is_finite()
        || !viewport.height.is_finite()
        || viewport.width <= 0.0
        || viewport.height <= 0.0
    {
        return (
            Vec::new(),
            BearingTargetRenderStats {
                total_commands: 0,
                rows_rendered: 0,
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
    let color_border_subtle = tokens.border.subtle.to_draw2d();
    let color_border_strong = tokens.border.strong.to_draw2d();
    let color_divider = tokens.border.divider.to_draw2d();
    let color_text_primary = tokens.text.primary.to_draw2d();
    let color_text_secondary = tokens.text.secondary.to_draw2d();
    let color_on_accent = tokens.text.on_accent.to_draw2d();
    let color_accent = tokens.accent.primary.to_draw2d();
    let color_accent_soft = tokens.accent.soft.to_draw2d();
    let color_sel_border = tokens.accent.selection_border.to_draw2d();
    let color_success = tokens.status.success.to_draw2d();
    let color_success_soft = tokens.status.success_soft.to_draw2d();
    let color_warning = tokens.status.warning.to_draw2d();
    let color_warning_soft = tokens.status.warning_soft.to_draw2d();
    let color_error = tokens.status.error.to_draw2d();
    let color_lcd_bg = tokens.lcd.background.to_draw2d();
    let color_lcd_digits = tokens.lcd.primary_digits.to_draw2d();

    let vw = viewport.width;
    let vh = viewport.height;
    let pad = 12.0_f32;
    let gap = 10.0_f32;
    let inner_w = (vw - pad * 2.0).max(0.0);

    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(0.0, 0.0, vw, vh),
        radii: [8.0; 4],
        fill: color_canvas,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_h = 46.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 6.0, inner_w * 0.48, 18.0),
        copy_value("panel_title"),
        14.0,
        color_text_primary,
    ));
    let mission_line = format!("{}：{}", COPY_MISSION_PREFIX, state.mission_name);
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 26.0, inner_w * 0.50, 14.0),
        &mission_line,
        10.5,
        color_text_secondary,
    ));

    let detected_count = state.targets.iter().filter(|t| t.detected).count();
    let weak_count = state.targets.len().saturating_sub(detected_count);
    let visible_sectors = state.sectors.len().min(MAX_VISIBLE_BEARING_SECTORS);

    let badge_w = 108.0_f32;
    let badge_h = 24.0_f32;
    let badge_y = pad + (header_h - badge_h) * 0.5;
    let b3_x = pad + inner_w - 10.0 - badge_w;
    let b2_x = b3_x - 8.0 - badge_w;
    let b1_x = b2_x - 8.0 - badge_w;
    if b1_x > pad + inner_w * 0.42 {
        let sector_badge = format!("{} {}", COPY_SECTOR_COUNT, visible_sectors);
        push_badge(
            &mut cmds,
            b1_x,
            badge_y,
            badge_w,
            badge_h,
            &sector_badge,
            color_accent_soft,
            color_sel_border,
            color_accent,
        );
        let det_badge = format!("{} {}", COPY_DETECTED_COUNT, detected_count);
        push_badge(
            &mut cmds,
            b2_x,
            badge_y,
            badge_w,
            badge_h,
            &det_badge,
            color_success_soft,
            color_success,
            color_success,
        );
        let weak_badge = format!("{} {}", COPY_WEAK_COUNT, weak_count);
        push_badge(
            &mut cmds,
            b3_x,
            badge_y,
            badge_w,
            badge_h,
            &weak_badge,
            color_warning_soft,
            color_warning,
            color_warning,
        );
    }

    let bearing_y = pad + header_h + gap;
    let footer_h = 46.0_f32;
    let bearing_h = (vh * 0.25).clamp(112.0, 176.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, bearing_y, inner_w, bearing_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, bearing_y + 8.0, inner_w * 0.5, 16.0),
        copy_value("section_bearing"),
        12.0,
        color_text_primary,
    ));

    let chart_x = pad + 14.0;
    let chart_y = bearing_y + 30.0;
    let chart_w = (inner_w - 28.0).max(0.0);
    let chart_h = (bearing_h - 54.0).max(20.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(chart_x, chart_y, chart_w, chart_h),
        radii: [4.0; 4],
        fill: color_lcd_bg,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tick_labels = ["-180", "-90", "0", "+90", "+180"];
    for (ti, label) in tick_labels.iter().enumerate() {
        let frac = (ti as f32) / 4.0;
        let tx = chart_x + frac * chart_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, chart_y + 2.0),
            end: Vec2::new(tx, chart_y + chart_h - 2.0),
            color: color_divider,
            width: 0.75,
            opacity: 0.55,
        });
        let tick_text = format!("{}{}", label, COPY_DEG_UNIT);
        let lx = (tx - 24.0).clamp(chart_x, (chart_x + chart_w - 50.0).max(chart_x));
        cmds.push(Draw2dCommand::text(
            clamped_rect(lx, chart_y + chart_h + 4.0, 52.0, 12.0),
            &tick_text,
            9.5,
            color_text_secondary,
        ));
    }

    if visible_sectors == 0 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                chart_x + 12.0,
                chart_y + chart_h * 0.4,
                chart_w - 24.0,
                16.0,
            ),
            COPY_EMPTY_SECTORS,
            11.0,
            color_text_secondary,
        ));
    } else {
        let slot_w = chart_w / (visible_sectors as f32);
        let bar_w = (slot_w - 2.0).max(2.0);
        for (idx, sector) in state.sectors.iter().take(visible_sectors).enumerate() {
            let energy = sanitize_unit(sector.energy_norm);
            let bx = chart_x + (idx as f32) * slot_w + 1.0;
            let bh = (energy * (chart_h - 8.0)).max(2.0);
            let by = chart_y + chart_h - 4.0 - bh;
            let fill_color = if energy >= 0.78 {
                color_error
            } else if energy >= 0.48 {
                color_warning
            } else {
                color_accent
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(bx, by, bar_w, bh),
                radii: [2.0; 4],
                fill: fill_color,
                stroke: color_none,
                stroke_width: 0.0,
                opacity: 0.92,
            });
            if energy >= 0.65 {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(bx, by),
                    end: Vec2::new(bx + bar_w, by),
                    color: color_lcd_digits,
                    width: 1.5,
                    opacity: 1.0,
                });
            }
        }
    }

    let list_y = bearing_y + bearing_h + gap;
    let footer_y = (vh - pad - footer_h).max(list_y + 80.0);
    let list_h = (footer_y - list_y - gap).max(80.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, list_y, inner_w, list_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, list_y + 8.0, inner_w * 0.5, 16.0),
        copy_value("section_targets"),
        12.0,
        color_text_primary,
    ));

    let hdr_y = list_y + 28.0;
    let col_id_x = pad + 12.0;
    let col_name_x = pad + inner_w * 0.10;
    let col_brg_x = pad + inner_w * 0.28;
    let col_rng_x = pad + inner_w * 0.37;
    let col_se_x = pad + inner_w * 0.47;
    let col_vel_x = pad + inner_w * 0.65;
    let col_mot_x = pad + inner_w * 0.77;
    let col_sta_x = pad + inner_w * 0.89;

    for (cx, label) in [
        (col_id_x, COPY_COL_ID),
        (col_name_x, COPY_COL_NAME),
        (col_brg_x, COPY_COL_BEARING),
        (col_rng_x, COPY_COL_RANGE),
        (col_se_x, COPY_COL_EXCESS),
        (col_vel_x, COPY_COL_VELOCITY),
        (col_mot_x, COPY_COL_MOTION),
        (col_sta_x, COPY_COL_STATUS),
    ] {
        cmds.push(Draw2dCommand::text(
            clamped_rect(cx, hdr_y, 92.0, 14.0),
            label,
            10.0,
            color_text_secondary,
        ));
    }

    let div_y = hdr_y + 18.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad + 8.0, div_y),
        end: Vec2::new(pad + inner_w - 8.0, div_y),
        color: color_divider,
        width: 1.0,
        opacity: 1.0,
    });

    let rows_rendered = state.targets.len().min(MAX_VISIBLE_TARGET_ROWS);
    let badge_detected_text = copy_value("badge_detected");
    let badge_weak_text = copy_value("badge_weak");

    if rows_rendered == 0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(pad + 14.0, div_y + 14.0, inner_w - 28.0, 48.0),
            radii: [5.0; 4],
            fill: color_card,
            stroke: color_border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(pad + 26.0, div_y + 30.0, inner_w - 52.0, 18.0),
            copy_value("empty_targets"),
            12.0,
            color_text_secondary,
        ));
    } else {
        let avail_h = (list_h - (div_y - list_y) - 10.0).max(24.0);
        let row_gap = 3.0_f32;
        let row_h = ((avail_h - row_gap * (rows_rendered.saturating_sub(1) as f32))
            / (rows_rendered as f32))
            .clamp(20.0, 28.0);
        let gauge_max_w = (inner_w * 0.09).clamp(38.0, 96.0);

        for (idx, row) in state.targets.iter().take(rows_rendered).enumerate() {
            let ry = div_y + 6.0 + (idx as f32) * (row_h + row_gap);
            let ty = ry + (row_h - 14.0) * 0.5;
            let row_bg = if idx % 2 == 0 {
                color_card
            } else {
                color_overlay
            };
            let row_stroke = if row.detected {
                color_border_subtle
            } else {
                color_warning
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(pad + 8.0, ry, inner_w - 16.0, row_h),
                radii: [4.0; 4],
                fill: row_bg,
                stroke: row_stroke,
                stroke_width: 0.75,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_id_x, ty, inner_w * 0.08, 14.0),
                &row.target_id,
                10.5,
                color_text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_name_x, ty, inner_w * 0.17, 14.0),
                &row.target_name,
                10.5,
                color_text_primary,
            ));
            let brg_text = format!("{:.1}{}", sanitize_f32(row.bearing_deg, 0.0), COPY_DEG_UNIT);
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_brg_x, ty, inner_w * 0.08, 14.0),
                &brg_text,
                10.5,
                color_lcd_digits,
            ));
            let rng_text = format!("{:.0}{}", sanitize_f32(row.range_m, 0.0), COPY_M_UNIT);
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_rng_x, ty, inner_w * 0.09, 14.0),
                &rng_text,
                10.5,
                color_text_secondary,
            ));

            let se_val = sanitize_f32(row.signal_excess_db, -15.0);
            let se_norm = ((se_val + 15.0) / 45.0).clamp(0.0, 1.0);
            let se_color = if row.detected {
                color_success
            } else {
                color_warning
            };
            let se_bar_y = ry + (row_h - 6.0) * 0.5;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(col_se_x, se_bar_y, gauge_max_w, 6.0),
                radii: [3.0; 4],
                fill: color_lcd_bg,
                stroke: color_none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(col_se_x, se_bar_y, (gauge_max_w * se_norm).max(2.0), 6.0),
                radii: [3.0; 4],
                fill: se_color,
                stroke: color_none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let se_text = format!("{:+.1}{}", se_val, COPY_DB_UNIT);
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_se_x + gauge_max_w + 6.0, ty, 64.0, 14.0),
                &se_text,
                10.0,
                se_color,
            ));

            let vel_val = sanitize_f32(row.radial_velocity_m_s, 0.0);
            let vel_text = format!("{:+.2}{}", vel_val, COPY_MPS_UNIT);
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_vel_x, ty, inner_w * 0.11, 14.0),
                &vel_text,
                10.0,
                color_text_primary,
            ));

            cmds.push(Draw2dCommand::text(
                clamped_rect(col_mot_x, ty, inner_w * 0.11, 14.0),
                &row.motion_label_zh,
                10.0,
                color_accent,
            ));

            let st_w = (inner_w * 0.09).clamp(52.0, 82.0);
            let st_h = (row_h - 6.0).clamp(14.0, 20.0);
            let st_y = ry + (row_h - st_h) * 0.5;
            if row.detected {
                push_badge(
                    &mut cmds,
                    col_sta_x,
                    st_y,
                    st_w,
                    st_h,
                    badge_detected_text,
                    color_success_soft,
                    color_success,
                    color_success,
                );
            } else {
                push_badge(
                    &mut cmds,
                    col_sta_x,
                    st_y,
                    st_w,
                    st_h,
                    badge_weak_text,
                    color_warning_soft,
                    color_warning,
                    color_warning,
                );
            }
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, footer_y, inner_w, footer_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let (avg_se, peak_se) = if state.targets.is_empty() {
        (0.0_f32, 0.0_f32)
    } else {
        let mut sum = 0.0_f32;
        let mut peak = f32::NEG_INFINITY;
        for t in &state.targets {
            let v = sanitize_f32(t.signal_excess_db, 0.0);
            sum += v;
            if v > peak {
                peak = v;
            }
        }
        (sum / (state.targets.len() as f32), peak)
    };
    let margin_text = format!(
        "{}：{:+.1}{}    {}：{:+.1}{}    {}",
        COPY_MARGIN_SUMMARY,
        avg_se,
        COPY_DB_UNIT,
        COPY_PEAK_MARGIN,
        peak_se,
        COPY_DB_UNIT,
        COPY_EXPORT_READY
    );
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pad + 16.0, footer_y + footer_h * 0.5),
        radius: 4.0,
        fill: if detected_count > 0 {
            color_success
        } else {
            color_warning
        },
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 28.0, footer_y + 15.0, inner_w * 0.55, 16.0),
        &margin_text,
        11.0,
        color_text_primary,
    ));

    let gauge_x = pad + inner_w * 0.58;
    let gauge_w = (inner_w * 0.22).clamp(60.0, 200.0);
    let gauge_y = footer_y + (footer_h - 8.0) * 0.5;
    let avg_norm = ((avg_se + 15.0) / 45.0).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(gauge_x, gauge_y, gauge_w, 8.0),
        radii: [4.0; 4],
        fill: color_lcd_bg,
        stroke: color_border_subtle,
        stroke_width: 0.75,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(gauge_x, gauge_y, (gauge_w * avg_norm).max(4.0), 8.0),
        radii: [4.0; 4],
        fill: if detected_count > 0 {
            color_success
        } else {
            color_warning
        },
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let btn_w = 132.0_f32;
    let btn_h = 30.0_f32;
    let btn_x = pad + inner_w - 10.0 - btn_w;
    let btn_y = footer_y + (footer_h - btn_h) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(btn_x, btn_y, btn_w, btn_h),
        radii: [5.0; 4],
        fill: color_accent,
        stroke: color_sel_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(btn_x + 18.0, btn_y + 8.0, btn_w - 28.0, 14.0),
        copy_value("action_export_csv"),
        11.0,
        color_on_accent,
    ));

    let total_commands = cmds.len();
    let stats = BearingTargetRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS,
    };
    (cmds, stats)
}
