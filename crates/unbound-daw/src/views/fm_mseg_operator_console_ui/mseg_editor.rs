use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_mseg_operator_console_ui::copy::{
    COPY_AXIS_LEVEL_HIGH, COPY_AXIS_LEVEL_LOW, COPY_AXIS_LEVEL_MID, COPY_BTN_ADD_POINT,
    COPY_BTN_REMOVE_POINT, COPY_LABEL_DEPTH, COPY_LABEL_LOOP_ZONE, COPY_LABEL_RELEASE_MARK,
    COPY_SECTION_MSEG, COPY_TEMPO_SYNC_OFF, COPY_TEMPO_SYNC_ON, channel_label_zh,
    format_percent_zh, format_point_summary_zh, format_time_sec_zh, loop_mode_zh,
};
use crate::views::fm_mseg_operator_console_ui::state::{
    ConsoleLoopMode, ConsoleMsegViewState, FM_CONSOLE_MSEG_CHANNELS, FM_CONSOLE_MSEG_MAX_POINTS,
    FmConsoleIntent, FmConsoleLayout, FmMsegOperatorConsoleState,
};
use crate::views::fm_mseg_operator_console_ui::theme_binding::FmConsoleThemeColors;

#[must_use]
pub fn evaluate_tension_curve(u: f32, tension: f32) -> f32 {
    let clamped_u = u.clamp(0.0, 1.0);
    let t = tension.clamp(-1.0, 1.0);
    if t.abs() < 1e-4 {
        clamped_u
    } else if t > 0.0 {
        let exp = 1.0 + t * 3.0;
        clamped_u.powf(exp)
    } else {
        let exp = 1.0 + (-t) * 3.0;
        1.0 - (1.0 - clamped_u).powf(exp)
    }
}

#[must_use]
pub fn mseg_point_to_screen(plot: Rect, time_sec: f32, level: f32, max_time_sec: f32) -> Vec2 {
    let safe_max = max_time_sec.max(0.25);
    let pad = 8.0_f32;
    let inner_w = (plot.size.x - pad * 2.0).max(16.0);
    let inner_h = (plot.size.y - pad * 2.0).max(16.0);
    let nx = (time_sec / safe_max).clamp(0.0, 1.0);
    let ny = level.clamp(0.0, 1.0);
    Vec2::new(
        plot.origin.x + pad + nx * inner_w,
        plot.origin.y + pad + (1.0 - ny) * inner_h,
    )
}

#[must_use]
pub fn mseg_tension_handle_pos(
    plot: Rect,
    channel: &ConsoleMsegViewState,
    seg_index: usize,
) -> Option<Vec2> {
    let count = channel.clamped_point_count();
    if seg_index + 1 >= count {
        return None;
    }
    let a = channel.points[seg_index];
    let b = channel.points[seg_index + 1];
    let max_t = channel.max_time_sec();
    let mid_t = (a.time_sec + b.time_sec) * 0.5;
    let shaped = evaluate_tension_curve(0.5, a.tension);
    let mid_lvl = a.level + (b.level - a.level) * shaped;
    Some(mseg_point_to_screen(plot, mid_t, mid_lvl, max_t))
}

#[must_use]
pub fn screen_to_mseg_coords(plot: Rect, pos: Vec2, max_time_sec: f32) -> (f32, f32) {
    let safe_max = max_time_sec.max(0.25);
    let pad = 8.0_f32;
    let inner_w = (plot.size.x - pad * 2.0).max(16.0);
    let inner_h = (plot.size.y - pad * 2.0).max(16.0);
    let nx = ((pos.x - (plot.origin.x + pad)) / inner_w).clamp(0.0, 1.0);
    let ny = (1.0 - (pos.y - (plot.origin.y + pad)) / inner_h).clamp(0.0, 1.0);
    (nx * safe_max, ny)
}

pub fn push_mseg_editor(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMsegOperatorConsoleState,
    layout: &FmConsoleLayout,
    colors: &FmConsoleThemeColors,
) {
    let panel = layout.mseg_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 180.0, 18.0),
        COPY_SECTION_MSEG,
        12.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let active_ch_idx = (state.active_mseg_channel as usize) % FM_CONSOLE_MSEG_CHANNELS;
    let active_accent = colors.channel_accents[active_ch_idx];
    let channel = state.active_channel();
    let count = channel.clamped_point_count();
    let max_t = channel.max_time_sec();

    for (idx, pill) in layout.mseg_channel_pills.iter().enumerate() {
        let is_active = idx == active_ch_idx;
        let pill_accent = colors.channel_accents[idx];
        let fill_color = if is_active {
            pill_accent
        } else {
            colors.card_bg
        };
        let border_color = if is_active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if is_active {
            colors.best_readable_text_on(fill_color)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *pill,
            radii: [5.0; 4],
            fill: FmConsoleThemeColors::draw2d(fill_color),
            stroke: FmConsoleThemeColors::draw2d(border_color),
            stroke_width: if is_active { 1.4 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 6.0,
                pill.origin.y + 5.0,
                (pill.size.x - 12.0).max(20.0),
                16.0,
            ),
            channel_label_zh(idx as u8),
            10.5,
            FmConsoleThemeColors::draw2d(text_color),
        ));
    }

    push_pill_button(
        cmds,
        layout.mseg_loop_btn,
        loop_mode_zh(channel.loop_mode),
        channel.loop_mode != ConsoleLoopMode::OneShot,
        colors.accent_primary,
        colors,
    );

    let sync_label = if channel.tempo_sync {
        COPY_TEMPO_SYNC_ON
    } else {
        COPY_TEMPO_SYNC_OFF
    };
    push_pill_button(
        cmds,
        layout.mseg_sync_btn,
        sync_label,
        channel.tempo_sync,
        colors.status_success,
        colors,
    );

    push_pill_button(
        cmds,
        layout.mseg_add_btn,
        COPY_BTN_ADD_POINT,
        count < FM_CONSOLE_MSEG_MAX_POINTS,
        colors.selection_fill,
        colors,
    );

    push_pill_button(
        cmds,
        layout.mseg_remove_btn,
        COPY_BTN_REMOVE_POINT,
        false,
        colors.card_bg,
        colors,
    );

    let plot = layout.mseg_plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for h_step in 1..4 {
        let frac = (h_step as f32) / 4.0;
        let y = plot.origin.y + 8.0 + frac * (plot.size.y - 16.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 2.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 2.0, y),
            color: FmConsoleThemeColors::draw2d(colors.grid_beat),
            width: 0.8,
            opacity: 0.7,
        });
    }

    for v_step in 1..8 {
        let frac = (v_step as f32) / 8.0;
        let x = plot.origin.x + 8.0 + frac * (plot.size.x - 16.0);
        let is_major = v_step % 2 == 0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 2.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 2.0),
            color: FmConsoleThemeColors::draw2d(if is_major {
                colors.grid_bar
            } else {
                colors.grid_beat
            }),
            width: if is_major { 1.0 } else { 0.7 },
            opacity: if is_major { 0.8 } else { 0.55 },
        });
    }

    let axis_x = panel.origin.x + 10.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(axis_x, plot.origin.y + 4.0, 36.0, 14.0),
        COPY_AXIS_LEVEL_HIGH,
        9.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(axis_x, plot.origin.y + plot.size.y * 0.5 - 7.0, 36.0, 14.0),
        COPY_AXIS_LEVEL_MID,
        9.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(axis_x, plot.origin.y + plot.size.y - 18.0, 36.0, 14.0),
        COPY_AXIS_LEVEL_LOW,
        9.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    if channel.loop_mode != ConsoleLoopMode::OneShot {
        let start_idx = (channel.loop_start_idx as usize).min(count.saturating_sub(1));
        let end_idx = (channel.loop_end_idx as usize).min(count.saturating_sub(1));
        if end_idx > start_idx {
            let p_start =
                mseg_point_to_screen(plot, channel.points[start_idx].time_sec, 1.0, max_t);
            let p_end = mseg_point_to_screen(plot, channel.points[end_idx].time_sec, 0.0, max_t);
            let loop_w = (p_end.x - p_start.x).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    p_start.x,
                    plot.origin.y + 2.0,
                    loop_w,
                    (plot.size.y - 4.0).max(4.0),
                ),
                fill: FmConsoleThemeColors::draw2d(colors.loop_region_fill),
                stroke: FmConsoleThemeColors::draw2d(colors.selection_border),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(p_start.x, plot.origin.y + 2.0),
                end: Vec2::new(p_start.x, plot.origin.y + plot.size.y - 2.0),
                color: FmConsoleThemeColors::draw2d(colors.selection_border),
                width: 1.4,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(p_end.x, plot.origin.y + 2.0),
                end: Vec2::new(p_end.x, plot.origin.y + plot.size.y - 2.0),
                color: FmConsoleThemeColors::draw2d(colors.selection_border),
                width: 1.4,
                opacity: 0.95,
            });
            let tag_w = 64.0_f32.min(loop_w);
            if tag_w >= 48.0 {
                cmds.push(Draw2dCommand::text(
                    Rect::new(p_start.x + 6.0, plot.origin.y + 6.0, tag_w, 14.0),
                    COPY_LABEL_LOOP_ZONE,
                    9.5,
                    FmConsoleThemeColors::draw2d(colors.text_primary),
                ));
            }
        }
    }

    let rel_idx = (channel.release_idx as usize).min(count.saturating_sub(1));
    let rel_pos = mseg_point_to_screen(plot, channel.points[rel_idx].time_sec, 0.5, max_t);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rel_pos.x, plot.origin.y + 2.0),
        end: Vec2::new(rel_pos.x, plot.origin.y + plot.size.y - 2.0),
        color: FmConsoleThemeColors::draw2d(colors.playhead),
        width: 1.2,
        opacity: 0.9,
    });
    let rel_label_x = (rel_pos.x + 4.0).min(plot.origin.x + plot.size.x - 52.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rel_label_x, plot.origin.y + plot.size.y - 18.0, 48.0, 14.0),
        COPY_LABEL_RELEASE_MARK,
        9.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let samples_per_seg = if count > 16 { 4_usize } else { 8_usize };
    let mut curve_pts = Vec::with_capacity(count * samples_per_seg + 1);
    for seg in 0..(count.saturating_sub(1)) {
        let a = channel.points[seg];
        let b = channel.points[seg + 1];
        for s in 0..samples_per_seg {
            let u = (s as f32) / (samples_per_seg as f32);
            let t = a.time_sec + (b.time_sec - a.time_sec) * u;
            let shaped = evaluate_tension_curve(u, a.tension);
            let lvl = a.level + (b.level - a.level) * shaped;
            curve_pts.push(mseg_point_to_screen(plot, t, lvl, max_t));
        }
    }
    let last_pt = channel.points[count - 1];
    curve_pts.push(mseg_point_to_screen(
        plot,
        last_pt.time_sec,
        last_pt.level,
        max_t,
    ));

    cmds.push(Draw2dCommand::Polyline {
        points: curve_pts,
        color: FmConsoleThemeColors::draw2d(colors.envelope_line),
        width: 2.2,
        closed: false,
        opacity: 1.0,
    });

    for seg in 0..(count.saturating_sub(1)) {
        if let Some(mid_pos) = mseg_tension_handle_pos(plot, channel, seg) {
            cmds.push(Draw2dCommand::Circle {
                center: mid_pos,
                radius: 3.0,
                fill: FmConsoleThemeColors::draw2d(colors.card_bg),
                stroke: FmConsoleThemeColors::draw2d(active_accent),
                stroke_width: 1.2,
                opacity: 0.95,
            });
        }
    }

    for (idx, pt) in channel.points.iter().enumerate().take(count) {
        let center = mseg_point_to_screen(plot, pt.time_sec, pt.level, max_t);
        let is_selected = state.selected_mseg_point == Some(idx as u8);
        if is_selected {
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: 7.5,
                fill: FmConsoleThemeColors::draw2d(colors.selection_fill),
                stroke: FmConsoleThemeColors::draw2d(colors.focus_ring),
                stroke_width: 1.6,
                opacity: 0.95,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: if is_selected { 4.8 } else { 3.8 },
            fill: FmConsoleThemeColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                colors.envelope_node
            }),
            stroke: FmConsoleThemeColors::draw2d(colors.canvas_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let status = layout.mseg_status_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.card_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let (sel_t, sel_lvl, sel_ten) = match state.selected_mseg_point {
        Some(idx) if (idx as usize) < count => {
            let p = channel.points[idx as usize];
            (p.time_sec, p.level, p.tension)
        }
        _ => (0.0, 0.0, 0.0),
    };
    let summary = format_point_summary_zh(
        state.selected_mseg_point,
        count as u8,
        sel_t,
        sel_lvl,
        sel_ten,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status.origin.x + 10.0,
            status.origin.y + 9.0,
            (status.size.x - 190.0).max(160.0),
            16.0,
        ),
        summary,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let depth_text = format!("{} {}", COPY_LABEL_DEPTH, format_percent_zh(channel.depth));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status.origin.x + status.size.x - 172.0,
            status.origin.y + 9.0,
            92.0,
            16.0,
        ),
        depth_text,
        10.0,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let time_end_label = format_time_sec_zh(max_t);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status.origin.x + status.size.x - 74.0,
            status.origin.y + 9.0,
            64.0,
            16.0,
        ),
        time_end_label,
        10.0,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));
}

#[must_use]
pub fn hit_test_mseg_editor(
    state: &FmMsegOperatorConsoleState,
    layout: &FmConsoleLayout,
    pos: Vec2,
) -> Option<FmConsoleIntent> {
    for (idx, pill) in layout.mseg_channel_pills.iter().enumerate() {
        if FmConsoleLayout::rect_contains(*pill, pos) {
            return Some(FmConsoleIntent::SelectMsegChannel(idx as u8));
        }
    }
    if FmConsoleLayout::rect_contains(layout.mseg_loop_btn, pos) {
        return Some(FmConsoleIntent::CycleMsegLoopMode);
    }
    if FmConsoleLayout::rect_contains(layout.mseg_sync_btn, pos) {
        return Some(FmConsoleIntent::ToggleMsegTempoSync);
    }

    let channel = state.active_channel();
    let count = channel.clamped_point_count();
    let max_t = channel.max_time_sec();

    if FmConsoleLayout::rect_contains(layout.mseg_add_btn, pos) {
        let mid_t = if let Some(sel) = state.selected_mseg_point {
            let idx = (sel as usize).min(count.saturating_sub(2));
            (channel.points[idx].time_sec + channel.points[idx + 1].time_sec) * 0.5
        } else {
            max_t * 0.5
        };
        return Some(FmConsoleIntent::AddMsegPoint {
            time_sec: mid_t,
            level: 0.65,
        });
    }
    if FmConsoleLayout::rect_contains(layout.mseg_remove_btn, pos) {
        let target = state
            .selected_mseg_point
            .filter(|idx| *idx > 0 && (*idx as usize) + 1 < count)
            .unwrap_or((count / 2) as u8);
        return Some(FmConsoleIntent::RemoveMsegPoint(target));
    }

    if FmConsoleLayout::rect_contains(layout.mseg_plot_rect, pos) {
        let mut best_pt: Option<(u8, f32)> = None;
        for (idx, pt) in channel.points.iter().enumerate().take(count) {
            let center = mseg_point_to_screen(layout.mseg_plot_rect, pt.time_sec, pt.level, max_t);
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq <= 10.0 * 10.0 && best_pt.is_none_or(|(_, prev_d)| dist_sq < prev_d) {
                best_pt = Some((idx as u8, dist_sq));
            }
        }
        if let Some((idx, _)) = best_pt {
            return Some(FmConsoleIntent::SelectMsegPoint(Some(idx)));
        }

        let mut best_ten: Option<(u8, f32)> = None;
        for seg in 0..(count.saturating_sub(1)) {
            if let Some(mid) = mseg_tension_handle_pos(layout.mseg_plot_rect, channel, seg) {
                let dx = pos.x - mid.x;
                let dy = pos.y - mid.y;
                let dist_sq = dx * dx + dy * dy;
                if dist_sq <= 9.0 * 9.0 && best_ten.is_none_or(|(_, prev_d)| dist_sq < prev_d) {
                    best_ten = Some((seg as u8, dist_sq));
                }
            }
        }
        if let Some((seg_idx, _)) = best_ten {
            let current_t = channel.points[seg_idx as usize].tension;
            let next_t = if current_t >= 0.0 {
                (current_t - 0.25).clamp(-1.0, 1.0)
            } else {
                (current_t + 0.25).clamp(-1.0, 1.0)
            };
            return Some(FmConsoleIntent::SetMsegTension {
                index: seg_idx,
                tension: next_t,
            });
        }

        let (time_sec, level) = screen_to_mseg_coords(layout.mseg_plot_rect, pos, max_t);
        if let Some(sel) = state.selected_mseg_point {
            return Some(FmConsoleIntent::MoveMsegPoint {
                index: sel,
                time_sec,
                level,
            });
        }
        return Some(FmConsoleIntent::SelectMsegPoint(None));
    }

    None
}

fn push_pill_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_bg: crate::views::studio_theme::palette::Rgba8,
    colors: &FmConsoleThemeColors,
) {
    let bg = if active { active_bg } else { colors.card_bg };
    let border = if active {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let fg = if active {
        colors.best_readable_text_on(bg)
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(bg),
        stroke: FmConsoleThemeColors::draw2d(border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 5.0,
            (rect.size.x - 16.0).max(20.0),
            16.0,
        ),
        label,
        10.5,
        FmConsoleThemeColors::draw2d(fg),
    ));
}
