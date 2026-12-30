use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::stipa_ans_monitor_ui::copy::{
    COPY_ACTION_EXPORT_CERT, COPY_ACTION_TOGGLE_ANS, COPY_ACTION_TOGGLE_TEST_SIGNAL,
    COPY_AMBIENT_NOISE_LABEL, COPY_ANS_BOOST_LABEL, COPY_ANS_DISABLED_BADGE, COPY_ANS_FROZEN_BADGE,
    COPY_ANS_TRACKING_BADGE, COPY_BADGE_FAIL, COPY_BADGE_PASS, COPY_CIS_SCORE_LABEL,
    COPY_EMPTY_BANDS, COPY_GRADE_LABEL, COPY_MTF_CHART_TITLE, COPY_MTF_HIGH_LEGEND,
    COPY_MTF_LOW_LEGEND, COPY_MTF_TI_LEGEND, COPY_PANEL_TITLE, COPY_STI_SCORE_LABEL,
};
use crate::views::stipa_ans_monitor_ui::state::{
    STIPA_ANS_MONITOR_DRAW2D_BUDGET, STIPA_MONITOR_BAND_COUNT, StipaAnsMonitorRenderStats,
    StipaAnsMonitorState,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn sanitize_value(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn format_octave_label(freq_hz: f32) -> String {
    let f = sanitize_value(freq_hz, 0.0).max(0.0);
    if f >= 1000.0 {
        let khz = f / 1000.0;
        if (khz - khz.round()).abs() < 0.01 {
            format!("{:.0}千赫", khz)
        } else {
            format!("{:.1}千赫", khz)
        }
    } else {
        format!("{:.0}赫", f)
    }
}

fn push_rounded_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    if cmds.len() >= STIPA_ANS_MONITOR_DRAW2D_BUDGET {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_line(
    cmds: &mut Vec<Draw2dCommand>,
    start: Vec2,
    end: Vec2,
    color: Draw2dColor,
    width: f32,
) {
    if cmds.len() >= STIPA_ANS_MONITOR_DRAW2D_BUDGET {
        return;
    }
    cmds.push(Draw2dCommand::Line {
        start,
        end,
        color,
        width,
        opacity: 1.0,
    });
}

fn push_circle(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    if cmds.len() >= STIPA_ANS_MONITOR_DRAW2D_BUDGET {
        return;
    }
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: impl Into<String>,
    size: f32,
    color: Draw2dColor,
) {
    if cmds.len() >= STIPA_ANS_MONITOR_DRAW2D_BUDGET {
        return;
    }
    cmds.push(Draw2dCommand::text(rect, text.into(), size, color));
}

pub fn build_stipa_ans_monitor_commands(
    state: &StipaAnsMonitorState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, StipaAnsMonitorRenderStats) {
    if !viewport_w.is_finite() || !viewport_h.is_finite() || viewport_w <= 0.0 || viewport_h <= 0.0
    {
        return (
            Vec::new(),
            StipaAnsMonitorRenderStats {
                primitive_count: 0,
                rendered_bands: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let transparent = Draw2dColor::Token(Token::NONE);

    let canvas_bg = tokens.surface.canvas.to_draw2d();
    let panel_bg = tokens.surface.panel.to_draw2d();
    let card_bg = tokens.surface.card.to_draw2d();
    let border_subtle = tokens.border.subtle.to_draw2d();
    let border_strong = tokens.border.strong.to_draw2d();
    let control_border = tokens.border.control_border.to_draw2d();
    let divider_color = tokens.border.divider.to_draw2d();
    let focus_ring = tokens.border.focus_ring.to_draw2d();

    let text_primary = tokens.text.primary.to_draw2d();
    let text_secondary = tokens.text.secondary.to_draw2d();
    let text_on_accent = tokens.text.on_accent.to_draw2d();

    let accent_primary = tokens.accent.primary.to_draw2d();
    let accent_soft = tokens.accent.soft.to_draw2d();
    let selection_fill = tokens.accent.selection_fill.to_draw2d();
    let selection_border = tokens.accent.selection_border.to_draw2d();

    let lcd_bg = tokens.lcd.background.to_draw2d();
    let lcd_border = tokens.lcd.border.to_draw2d();
    let lcd_digits = tokens.lcd.primary_digits.to_draw2d();

    let meter_track = tokens.acoustic_meter.track_bg.to_draw2d();
    let meter_green = tokens.acoustic_meter.green.to_draw2d();
    let meter_yellow = tokens.acoustic_meter.yellow.to_draw2d();
    let meter_red = tokens.acoustic_meter.red.to_draw2d();

    let status_ok = tokens.status.success.to_draw2d();
    let status_ok_soft = tokens.status.success_soft.to_draw2d();
    let status_warn = tokens.status.warning.to_draw2d();
    let status_warn_soft = tokens.status.warning_soft.to_draw2d();
    let status_err = tokens.status.error.to_draw2d();
    let status_err_soft = tokens.status.error_soft.to_draw2d();

    let mut cmds = Vec::with_capacity(128);
    let pad = 12.0;
    let gap = 10.0;
    let inner_w = (viewport_w - pad * 2.0).max(20.0);

    push_rounded_rect(
        &mut cmds,
        Rect::new(0.0, 0.0, viewport_w, viewport_h),
        0.0,
        canvas_bg,
        transparent,
        0.0,
    );

    let header_h = 52.0_f32.min((viewport_h - pad * 2.0).max(24.0));
    let header_rect = Rect::new(pad, pad, inner_w, header_h);
    push_rounded_rect(&mut cmds, header_rect, 8.0, panel_bg, border_strong, 1.0);
    push_text(
        &mut cmds,
        Rect::new(pad + 14.0, pad + 8.0, (inner_w - 170.0).max(80.0), 18.0),
        COPY_PANEL_TITLE,
        14.0,
        text_primary,
    );
    push_text(
        &mut cmds,
        Rect::new(pad + 14.0, pad + 29.0, (inner_w - 170.0).max(80.0), 14.0),
        format!("{} · {}", state.venue_name, state.active_zone_name),
        10.5,
        text_secondary,
    );

    let badge_w = 132.0_f32.min(inner_w * 0.4);
    let badge_h = 26.0;
    let badge_x = (pad + inner_w - badge_w - 12.0).max(pad + 8.0);
    let badge_y = pad + (header_h - badge_h) * 0.5;
    let badge_fill = if state.compliant {
        status_ok_soft
    } else {
        status_err_soft
    };
    let badge_stroke = if state.compliant {
        status_ok
    } else {
        status_err
    };
    let badge_label = if state.compliant {
        COPY_BADGE_PASS
    } else {
        COPY_BADGE_FAIL
    };
    push_rounded_rect(
        &mut cmds,
        Rect::new(badge_x, badge_y, badge_w, badge_h),
        6.0,
        badge_fill,
        badge_stroke,
        1.0,
    );
    push_circle(
        &mut cmds,
        Vec2::new(badge_x + 12.0, badge_y + badge_h * 0.5),
        4.0,
        badge_stroke,
        transparent,
        0.0,
    );
    push_text(
        &mut cmds,
        Rect::new(
            badge_x + 22.0,
            badge_y + 5.5,
            (badge_w - 28.0).max(20.0),
            15.0,
        ),
        badge_label,
        10.5,
        badge_stroke,
    );

    let footer_h = 44.0_f32.min((viewport_h * 0.16).max(28.0));
    let footer_y = (viewport_h - pad - footer_h).max(pad + header_h + gap);
    let body_y = pad + header_h + gap;
    let body_h = (footer_y - body_y - gap).max(40.0);

    let kpi_h = (body_h * 0.34).clamp(76.0, 124.0);
    let kpi_col_gap = gap;
    let kpi_w = ((inner_w - kpi_col_gap * 2.0) / 3.0).max(20.0);

    let sti_rect = Rect::new(pad, body_y, kpi_w, kpi_h);
    push_rounded_rect(&mut cmds, sti_rect, 8.0, card_bg, border_subtle, 1.0);
    push_text(
        &mut cmds,
        Rect::new(
            sti_rect.origin.x + 12.0,
            sti_rect.origin.y + 10.0,
            (kpi_w - 24.0).max(20.0),
            14.0,
        ),
        COPY_STI_SCORE_LABEL,
        10.5,
        text_secondary,
    );
    let sti_val = clamp_unit(state.sti_score);
    let sti_min = clamp_unit(state.min_required_sti);
    push_rounded_rect(
        &mut cmds,
        Rect::new(
            sti_rect.origin.x + 12.0,
            sti_rect.origin.y + 28.0,
            (kpi_w * 0.48).max(48.0),
            28.0,
        ),
        5.0,
        lcd_bg,
        lcd_border,
        1.0,
    );
    push_text(
        &mut cmds,
        Rect::new(
            sti_rect.origin.x + 20.0,
            sti_rect.origin.y + 32.0,
            (kpi_w * 0.44).max(36.0),
            20.0,
        ),
        format!("{:.2}", sti_val),
        16.0,
        lcd_digits,
    );
    push_text(
        &mut cmds,
        Rect::new(
            sti_rect.origin.x + (kpi_w * 0.54).max(64.0),
            sti_rect.origin.y + 33.0,
            (kpi_w * 0.40).max(30.0),
            18.0,
        ),
        format!("{}：{}", COPY_GRADE_LABEL, state.grade_label_zh),
        10.5,
        if state.compliant {
            status_ok
        } else {
            status_err
        },
    );
    let sti_bar_x = sti_rect.origin.x + 12.0;
    let sti_bar_y = sti_rect.origin.y + kpi_h - 22.0;
    let sti_bar_w = (kpi_w - 24.0).max(20.0);
    push_rounded_rect(
        &mut cmds,
        Rect::new(sti_bar_x, sti_bar_y, sti_bar_w, 10.0),
        4.0,
        meter_track,
        transparent,
        0.0,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(sti_bar_x, sti_bar_y, (sti_bar_w * sti_val).max(2.0), 10.0),
        4.0,
        if state.compliant {
            meter_green
        } else {
            meter_red
        },
        transparent,
        0.0,
    );
    let thresh_x = sti_bar_x + sti_bar_w * sti_min;
    push_line(
        &mut cmds,
        Vec2::new(thresh_x, sti_bar_y - 3.0),
        Vec2::new(thresh_x, sti_bar_y + 13.0),
        focus_ring,
        1.5,
    );

    let cis_x = pad + kpi_w + kpi_col_gap;
    let cis_rect = Rect::new(cis_x, body_y, kpi_w, kpi_h);
    push_rounded_rect(&mut cmds, cis_rect, 8.0, card_bg, border_subtle, 1.0);
    push_text(
        &mut cmds,
        Rect::new(cis_x + 12.0, body_y + 10.0, (kpi_w - 24.0).max(20.0), 14.0),
        COPY_CIS_SCORE_LABEL,
        10.5,
        text_secondary,
    );
    let cis_val = clamp_unit(state.cis_score);
    push_rounded_rect(
        &mut cmds,
        Rect::new(cis_x + 12.0, body_y + 28.0, (kpi_w * 0.48).max(48.0), 28.0),
        5.0,
        lcd_bg,
        lcd_border,
        1.0,
    );
    push_text(
        &mut cmds,
        Rect::new(cis_x + 20.0, body_y + 32.0, (kpi_w * 0.44).max(36.0), 20.0),
        format!("{:.2}", cis_val),
        16.0,
        lcd_digits,
    );
    push_text(
        &mut cmds,
        Rect::new(
            cis_x + (kpi_w * 0.54).max(64.0),
            body_y + 34.0,
            (kpi_w * 0.40).max(30.0),
            16.0,
        ),
        format!("最低限值 {:.2}", sti_min),
        10.0,
        text_secondary,
    );
    let cis_bar_x = cis_x + 12.0;
    let cis_bar_y = body_y + kpi_h - 22.0;
    let cis_bar_w = (kpi_w - 24.0).max(20.0);
    push_rounded_rect(
        &mut cmds,
        Rect::new(cis_bar_x, cis_bar_y, cis_bar_w, 10.0),
        4.0,
        meter_track,
        transparent,
        0.0,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(cis_bar_x, cis_bar_y, (cis_bar_w * cis_val).max(2.0), 10.0),
        4.0,
        accent_primary,
        transparent,
        0.0,
    );

    let ans_x = pad + (kpi_w + kpi_col_gap) * 2.0;
    let ans_rect = Rect::new(ans_x, body_y, kpi_w, kpi_h);
    push_rounded_rect(&mut cmds, ans_rect, 8.0, card_bg, border_subtle, 1.0);
    let (ans_badge_text, ans_badge_bg, ans_badge_fg) = if !state.ans_enabled {
        (COPY_ANS_DISABLED_BADGE, panel_bg, text_secondary)
    } else if state.ans_frozen_on_paging {
        (COPY_ANS_FROZEN_BADGE, status_warn_soft, status_warn)
    } else {
        (COPY_ANS_TRACKING_BADGE, status_ok_soft, status_ok)
    };
    push_rounded_rect(
        &mut cmds,
        Rect::new(ans_x + 12.0, body_y + 8.0, (kpi_w - 24.0).max(24.0), 20.0),
        5.0,
        ans_badge_bg,
        ans_badge_fg,
        0.8,
    );
    push_circle(
        &mut cmds,
        Vec2::new(ans_x + 22.0, body_y + 18.0),
        3.5,
        ans_badge_fg,
        transparent,
        0.0,
    );
    push_text(
        &mut cmds,
        Rect::new(ans_x + 30.0, body_y + 11.0, (kpi_w - 46.0).max(16.0), 14.0),
        ans_badge_text,
        9.5,
        ans_badge_fg,
    );

    let ambient = sanitize_value(state.ambient_noise_dba, 30.0).clamp(30.0, 110.0);
    let ambient_ratio = ((ambient - 30.0) / 80.0).clamp(0.0, 1.0);
    let boost = sanitize_value(state.applied_ans_boost_db, 0.0).clamp(0.0, 18.0);
    let boost_ratio = (boost / 18.0).clamp(0.0, 1.0);

    let m_w = (kpi_w - 24.0).max(20.0);
    push_text(
        &mut cmds,
        Rect::new(ans_x + 12.0, body_y + 34.0, m_w, 13.0),
        format!("{} {:.1} 分贝", COPY_AMBIENT_NOISE_LABEL, ambient),
        9.5,
        text_secondary,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(ans_x + 12.0, body_y + 49.0, m_w, 8.0),
        3.0,
        meter_track,
        transparent,
        0.0,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(
            ans_x + 12.0,
            body_y + 49.0,
            (m_w * ambient_ratio).max(2.0),
            8.0,
        ),
        3.0,
        if ambient_ratio > 0.75 {
            meter_red
        } else if ambient_ratio > 0.50 {
            meter_yellow
        } else {
            meter_green
        },
        transparent,
        0.0,
    );

    push_text(
        &mut cmds,
        Rect::new(ans_x + 12.0, body_y + kpi_h - 33.0, m_w, 13.0),
        format!("{} +{:.1} 分贝", COPY_ANS_BOOST_LABEL, boost),
        9.5,
        text_secondary,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(ans_x + 12.0, body_y + kpi_h - 18.0, m_w, 8.0),
        3.0,
        meter_track,
        transparent,
        0.0,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(
            ans_x + 12.0,
            body_y + kpi_h - 18.0,
            (m_w * boost_ratio).max(2.0),
            8.0,
        ),
        3.0,
        if state.ans_frozen_on_paging {
            status_warn
        } else {
            accent_primary
        },
        transparent,
        0.0,
    );

    let chart_y = body_y + kpi_h + gap;
    let chart_h = (footer_y - chart_y - gap).max(60.0);
    let chart_rect = Rect::new(pad, chart_y, inner_w, chart_h);
    push_rounded_rect(&mut cmds, chart_rect, 8.0, panel_bg, border_strong, 1.0);
    push_text(
        &mut cmds,
        Rect::new(pad + 14.0, chart_y + 10.0, (inner_w * 0.55).max(80.0), 15.0),
        COPY_MTF_CHART_TITLE,
        11.5,
        text_primary,
    );

    let legend_x = (pad + inner_w - 230.0).max(pad + inner_w * 0.5);
    push_rounded_rect(
        &mut cmds,
        Rect::new(legend_x, chart_y + 12.0, 10.0, 10.0),
        2.0,
        accent_primary,
        transparent,
        0.0,
    );
    push_text(
        &mut cmds,
        Rect::new(legend_x + 14.0, chart_y + 10.0, 56.0, 14.0),
        COPY_MTF_LOW_LEGEND,
        9.5,
        text_secondary,
    );
    push_rounded_rect(
        &mut cmds,
        Rect::new(legend_x + 74.0, chart_y + 12.0, 10.0, 10.0),
        2.0,
        accent_soft,
        accent_primary,
        0.8,
    );
    push_text(
        &mut cmds,
        Rect::new(legend_x + 88.0, chart_y + 10.0, 56.0, 14.0),
        COPY_MTF_HIGH_LEGEND,
        9.5,
        text_secondary,
    );
    push_circle(
        &mut cmds,
        Vec2::new(legend_x + 153.0, chart_y + 17.0),
        4.0,
        status_ok,
        transparent,
        0.0,
    );
    push_text(
        &mut cmds,
        Rect::new(legend_x + 162.0, chart_y + 10.0, 60.0, 14.0),
        COPY_MTF_TI_LEGEND,
        9.5,
        text_secondary,
    );

    let plot_x = pad + 44.0;
    let plot_y = chart_y + 34.0;
    let plot_w = (inner_w - 60.0).max(40.0);
    let plot_h = (chart_h - 68.0).max(24.0);

    let grid_levels = [0.25_f32, 0.50, 0.75, 1.0];
    for level in grid_levels {
        let gy = plot_y + plot_h * (1.0 - level);
        let is_threshold = (level - 0.50).abs() < 0.001;
        push_line(
            &mut cmds,
            Vec2::new(plot_x, gy),
            Vec2::new(plot_x + plot_w, gy),
            if is_threshold {
                focus_ring
            } else {
                divider_color
            },
            if is_threshold { 1.4 } else { 0.8 },
        );
        push_text(
            &mut cmds,
            Rect::new(pad + 10.0, gy - 6.0, 30.0, 12.0),
            format!("{:.2}", level),
            8.5,
            text_secondary,
        );
    }

    let band_count = state.octave_bars.len().min(STIPA_MONITOR_BAND_COUNT);
    if band_count == 0 {
        push_text(
            &mut cmds,
            Rect::new(plot_x + 16.0, plot_y + plot_h * 0.45, plot_w - 32.0, 18.0),
            COPY_EMPTY_BANDS,
            11.0,
            text_secondary,
        );
    } else {
        let slot_w = plot_w / band_count as f32;
        let pair_gap = 4.0;
        let bar_w = ((slot_w * 0.34).clamp(6.0, 28.0)).min((slot_w - 8.0).max(4.0) * 0.5);
        for (idx, band) in state.octave_bars.iter().take(band_count).enumerate() {
            let slot_x = plot_x + idx as f32 * slot_w;
            let selected = state.selected_band == Some(idx);
            if selected {
                push_rounded_rect(
                    &mut cmds,
                    Rect::new(
                        slot_x + 3.0,
                        plot_y - 4.0,
                        (slot_w - 6.0).max(6.0),
                        plot_h + 26.0,
                    ),
                    6.0,
                    selection_fill,
                    selection_border,
                    1.2,
                );
            }

            let center_x = slot_x + slot_w * 0.5;
            let low_ratio = clamp_unit(band.mtf_low);
            let high_ratio = clamp_unit(band.mtf_high);
            let ti_ratio = clamp_unit(band.transmission_index);

            let low_h = (plot_h * low_ratio).max(2.0);
            let high_h = (plot_h * high_ratio).max(2.0);
            let low_x = center_x - pair_gap * 0.5 - bar_w;
            let high_x = center_x + pair_gap * 0.5;

            push_rounded_rect(
                &mut cmds,
                Rect::new(low_x, plot_y + plot_h - low_h, bar_w, low_h),
                3.0,
                if band.compliant {
                    accent_primary
                } else {
                    status_err
                },
                transparent,
                0.0,
            );
            push_rounded_rect(
                &mut cmds,
                Rect::new(high_x, plot_y + plot_h - high_h, bar_w, high_h),
                3.0,
                if band.compliant {
                    accent_soft
                } else {
                    status_err_soft
                },
                if band.compliant {
                    accent_primary
                } else {
                    status_err
                },
                0.8,
            );

            let ti_y = plot_y + plot_h * (1.0 - ti_ratio);
            push_line(
                &mut cmds,
                Vec2::new(low_x - 2.0, ti_y),
                Vec2::new(high_x + bar_w + 2.0, ti_y),
                if band.compliant {
                    status_ok
                } else {
                    status_err
                },
                1.6,
            );
            push_circle(
                &mut cmds,
                Vec2::new(center_x, ti_y),
                3.5,
                if band.compliant {
                    status_ok
                } else {
                    status_err
                },
                card_bg,
                0.8,
            );

            push_text(
                &mut cmds,
                Rect::new(
                    slot_x + 2.0,
                    plot_y + plot_h + 6.0,
                    (slot_w - 4.0).max(16.0),
                    14.0,
                ),
                format_octave_label(band.octave_hz),
                9.5,
                if selected {
                    text_primary
                } else {
                    text_secondary
                },
            );
        }
    }

    let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);
    push_rounded_rect(&mut cmds, footer_rect, 8.0, panel_bg, border_subtle, 1.0);
    let btn_count = 3_usize;
    let btn_gap = 10.0;
    let btn_w = ((inner_w - 24.0 - btn_gap * (btn_count - 1) as f32) / btn_count as f32).max(24.0);
    let btn_h = (footer_h - 14.0).max(18.0);
    let btn_y = footer_y + (footer_h - btn_h) * 0.5;

    let buttons = [
        (COPY_ACTION_TOGGLE_ANS, state.ans_enabled),
        (COPY_ACTION_TOGGLE_TEST_SIGNAL, state.test_signal_active),
        (COPY_ACTION_EXPORT_CERT, false),
    ];

    for (idx, (label, active)) in buttons.iter().enumerate() {
        let bx = pad + 12.0 + idx as f32 * (btn_w + btn_gap);
        push_rounded_rect(
            &mut cmds,
            Rect::new(bx, btn_y, btn_w, btn_h),
            6.0,
            if *active { accent_primary } else { card_bg },
            if *active { focus_ring } else { control_border },
            1.0,
        );
        push_text(
            &mut cmds,
            Rect::new(
                bx + 10.0,
                btn_y + (btn_h - 14.0) * 0.5,
                (btn_w - 20.0).max(12.0),
                14.0,
            ),
            *label,
            10.5,
            if *active {
                text_on_accent
            } else {
                text_primary
            },
        );
    }

    let primitive_count = cmds.len();
    let stats = StipaAnsMonitorRenderStats {
        primitive_count,
        rendered_bands: band_count,
        within_budget: primitive_count <= STIPA_ANS_MONITOR_DRAW2D_BUDGET,
    };
    (cmds, stats)
}
