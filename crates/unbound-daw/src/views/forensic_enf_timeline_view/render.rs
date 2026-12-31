use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::forensic_enf_timeline_view::copy::{
    COPY_EMPTY_TIMELINE, audition_mode_label_zh, copy_by_key, format_ncc_percent_zh,
    format_offset_tick_zh, format_pin_detail_zh, format_snr_readout_zh, format_time_tick_zh,
};
use crate::views::forensic_enf_timeline_view::state::{
    FORENSIC_ENF_MAX_VISIBLE_PINS, FORENSIC_ENF_MAX_VISIBLE_POINTS,
    FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET, ForensicEnfTimelineRenderStats, ForensicEnfTimelineState,
    TimelineLayout, sanitize_finite, sanitize_unit,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ForensicEnfTimelineState,
    tokens: &StudioThemeTokens,
    layout: &TimelineLayout,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = (layout.header.size.x * 0.56).max(40.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header.origin.x + 12.0,
            layout.header.origin.y + 6.0,
            title_w,
            18.0,
        ),
        copy_by_key("panel_title"),
        13.5,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header.origin.x + 12.0,
            layout.header.origin.y + 25.0,
            title_w,
            14.0,
        ),
        state.exhibit_label.as_str(),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_w = (layout.header.size.x * 0.22).clamp(96.0, 180.0);
    let badge_x = layout.header.origin.x + layout.header.size.x - badge_w - 12.0;
    let badge_rect = Rect::new(badge_x, layout.header.origin.y + 9.0, badge_w, 26.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 6.0,
            (badge_rect.size.x - 16.0).max(16.0),
            14.0,
        ),
        state.grid_standard_label_zh.as_str(),
        10.0,
        tokens.accent.primary.to_draw2d(),
    ));

    let snr_w = 132.0_f32.min((layout.header.size.x * 0.2).max(40.0));
    let snr_x = (badge_x - snr_w - 10.0).max(layout.header.origin.x + 12.0);
    let snr_text = format_snr_readout_zh(state.mean_snr_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(snr_x, layout.header.origin.y + 15.0, snr_w, 16.0),
        snr_text,
        10.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
}

fn push_verdict_banner(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ForensicEnfTimelineState,
    tokens: &StudioThemeTokens,
    layout: &TimelineLayout,
) {
    let ncc = sanitize_unit(state.ncc_score);
    let (fill, border, text_color) = if state.verdict_tampered {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    } else if ncc >= 0.85 && sanitize_finite(state.mean_snr_db, 0.0) >= 10.0 {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
        )
    } else {
        (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        )
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.verdict_banner,
        radii: [6.0; 4],
        fill,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            layout.verdict_banner.origin.x + 16.0,
            layout.verdict_banner.origin.y + layout.verdict_banner.size.y * 0.5,
        ),
        radius: 4.5,
        fill: border,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let left_text_w = (layout.verdict_banner.size.x * 0.62).max(40.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.verdict_banner.origin.x + 28.0,
            layout.verdict_banner.origin.y + 9.0,
            left_text_w,
            16.0,
        ),
        state.verdict_label_zh.as_str(),
        11.0,
        text_color,
    ));

    if let Some(pin_idx) = state.selected_pin_index
        && let Some(pin) = state.anomaly_pins.get(pin_idx)
    {
        let detail = format_pin_detail_zh(
            pin.frame_index,
            pin.kind_label_zh.as_str(),
            pin.severity_0_100,
        );
        let detail_w = (layout.verdict_banner.size.x * 0.34).max(40.0);
        let detail_x =
            layout.verdict_banner.origin.x + layout.verdict_banner.size.x - detail_w - 12.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                detail_x,
                layout.verdict_banner.origin.y + 9.0,
                detail_w,
                16.0,
            ),
            detail,
            10.0,
            tokens.text.primary.to_draw2d(),
        ));
    }
}

fn push_plot_area(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ForensicEnfTimelineState,
    tokens: &StudioThemeTokens,
    layout: &TimelineLayout,
) -> (usize, usize) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.plot_card,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let plot = layout.plot_area;
    cmds.push(Draw2dCommand::Rect {
        rect: plot,
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.lcd.border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut max_abs_mhz: f32 = 50.0;
    let visible_count = state.points.len().min(FORENSIC_ENF_MAX_VISIBLE_POINTS);
    let visible_points = &state.points[..visible_count];
    for point in visible_points {
        let ext = sanitize_finite(point.extracted_offset_mhz, 0.0).abs();
        let ref_val = sanitize_finite(point.reference_offset_mhz, 0.0).abs();
        if ext > max_abs_mhz {
            max_abs_mhz = ext;
        }
        if ref_val > max_abs_mhz {
            max_abs_mhz = ref_val;
        }
    }
    let range_mhz = (max_abs_mhz * 1.15).max(50.0);

    let h_steps = 4_usize;
    let mut step = 0;
    while step <= h_steps {
        let t = step as f32 / h_steps as f32;
        let y = plot.origin.y + plot.size.y * t;
        let is_zero = step == h_steps / 2;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: if is_zero {
                tokens.timeline.grid_bar.to_draw2d()
            } else {
                tokens.timeline.grid_subdivision.to_draw2d()
            },
            width: if is_zero { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        let tick_val = range_mhz * (1.0 - 2.0 * t);
        let tick_label = format_offset_tick_zh(tick_val);
        cmds.push(Draw2dCommand::text(
            Rect::new(layout.plot_card.origin.x + 4.0, y - 7.0, 48.0, 14.0),
            tick_label,
            9.0,
            tokens.timeline.ruler_text.to_draw2d(),
        ));
        step += 1;
    }

    let min_time = visible_points
        .first()
        .map_or(0.0, |p| sanitize_finite(p.time_sec, 0.0).max(0.0));
    let max_time = visible_points.last().map_or(60.0, |p| {
        sanitize_finite(p.time_sec, min_time + 1.0).max(min_time + 1.0)
    });
    let v_steps = 5_usize;
    let mut v = 0;
    while v <= v_steps {
        let t = v as f32 / v_steps as f32;
        let x = plot.origin.x + plot.size.x * t;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: tokens.timeline.grid_beat.to_draw2d(),
            width: 0.75,
            opacity: 0.7,
        });
        let time_val = min_time + (max_time - min_time) * t;
        let tick_label = format_time_tick_zh(time_val);
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 18.0, plot.origin.y + plot.size.y + 4.0, 42.0, 14.0),
            tick_label,
            9.0,
            tokens.timeline.ruler_text.to_draw2d(),
        ));
        v += 1;
    }

    if visible_points.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + 16.0,
                plot.origin.y + plot.size.y * 0.5 - 8.0,
                (plot.size.x - 32.0).max(40.0),
                18.0,
            ),
            COPY_EMPTY_TIMELINE,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
        return (0, 0);
    }

    let mut ref_pts = Vec::with_capacity(visible_points.len());
    let mut ext_pts = Vec::with_capacity(visible_points.len());
    let mut anomaly_centers = Vec::new();
    let denom = visible_points.len().saturating_sub(1).max(1) as f32;

    for (idx, point) in visible_points.iter().enumerate() {
        let norm_x = if visible_points.len() == 1 {
            0.5
        } else {
            idx as f32 / denom
        };
        let x = plot.origin.x + plot.size.x * norm_x;
        let ref_norm =
            (sanitize_finite(point.reference_offset_mhz, 0.0) / range_mhz).clamp(-1.0, 1.0);
        let ext_norm =
            (sanitize_finite(point.extracted_offset_mhz, 0.0) / range_mhz).clamp(-1.0, 1.0);
        let ref_y = plot.origin.y + plot.size.y * (0.5 - ref_norm * 0.46);
        let ext_y = plot.origin.y + plot.size.y * (0.5 - ext_norm * 0.46);
        ref_pts.push(Vec2::new(x, ref_y));
        ext_pts.push(Vec2::new(x, ext_y));
        if point.has_anomaly {
            anomaly_centers.push(Vec2::new(x, ext_y));
        }
    }

    cmds.push(Draw2dCommand::Polyline {
        points: ref_pts,
        color: tokens.waveform.envelope_line.to_draw2d(),
        width: 1.6,
        closed: false,
        opacity: 0.9,
    });

    cmds.push(Draw2dCommand::Polyline {
        points: ext_pts,
        color: tokens.accent.primary.to_draw2d(),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    for center in anomaly_centers {
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: 3.5,
            fill: tokens.status.error.to_draw2d(),
            stroke: tokens.lcd.background.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let pin_count = state.anomaly_pins.len().min(FORENSIC_ENF_MAX_VISIBLE_PINS);
    for (idx, pin) in state.anomaly_pins[..pin_count].iter().enumerate() {
        let norm_x = sanitize_unit(pin.norm_x);
        let px = plot.origin.x + plot.size.x * norm_x;
        let is_selected = pin.selected || state.selected_pin_index == Some(idx);
        let pin_color = if is_selected {
            tokens.border.focus_ring.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        };
        let pin_width = if is_selected { 2.0 } else { 1.2 };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, plot.origin.y),
            end: Vec2::new(px, plot.origin.y + plot.size.y),
            color: pin_color,
            width: pin_width,
            opacity: 0.95,
        });
        let sev_ratio = f32::from(pin.severity_0_100.min(100)) / 100.0;
        let marker_h = (8.0 + sev_ratio * 10.0).min(plot.size.y * 0.25);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(px - 4.0, plot.origin.y + 2.0, 8.0, marker_h),
            radii: [2.0; 4],
            fill: pin_color,
            stroke: if is_selected {
                tokens.text.primary.to_draw2d()
            } else {
                transparent_color()
            },
            stroke_width: if is_selected { 1.0 } else { 0.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(px, plot.origin.y + marker_h + 7.0),
            radius: if is_selected { 4.5 } else { 3.2 },
            fill: pin_color,
            stroke: tokens.lcd.background.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    (visible_points.len(), pin_count)
}

fn push_ncc_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ForensicEnfTimelineState,
    tokens: &StudioThemeTokens,
    layout: &TimelineLayout,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.ncc_strip,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let ncc = sanitize_unit(state.ncc_score);
    let label = format_ncc_percent_zh(ncc);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.ncc_strip.origin.x + 12.0,
            layout.ncc_strip.origin.y + 6.0,
            190.0_f32.min((layout.ncc_strip.size.x * 0.4).max(40.0)),
            14.0,
        ),
        label,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));

    let bar_x = layout.ncc_strip.origin.x + 12.0;
    let bar_y = layout.ncc_strip.origin.y + 24.0;
    let bar_w = (layout.ncc_strip.size.x - 24.0).max(20.0);
    let bar_h = 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let bar_fill_color = if ncc >= 0.85 {
        tokens.acoustic_meter.green.to_draw2d()
    } else if ncc >= 0.6 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.red.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, (bar_w * ncc).max(2.0), bar_h),
        radii: [4.0; 4],
        fill: bar_fill_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let visible_count = state.points.len().min(FORENSIC_ENF_MAX_VISIBLE_POINTS);
    if visible_count >= 2 {
        let denom = visible_count.saturating_sub(1).max(1) as f32;
        let mut snr_pts = Vec::with_capacity(visible_count);
        for (idx, point) in state.points[..visible_count].iter().enumerate() {
            let norm_x = idx as f32 / denom;
            let norm_snr = (sanitize_finite(point.snr_db, 0.0) / 40.0).clamp(0.0, 1.0);
            snr_pts.push(Vec2::new(
                bar_x + bar_w * norm_x,
                bar_y + bar_h * (1.0 - norm_snr),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: snr_pts,
            color: tokens.lcd.active_glow.to_draw2d(),
            width: 1.1,
            closed: false,
            opacity: 0.85,
        });
    }
}

fn push_legend_bar(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    layout: &TimelineLayout,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.legend_bar,
        radii: [5.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let entries = [
        (
            copy_by_key("legend_extracted"),
            tokens.accent.primary.to_draw2d(),
        ),
        (
            copy_by_key("legend_reference"),
            tokens.waveform.envelope_line.to_draw2d(),
        ),
        (
            copy_by_key("legend_anomaly"),
            tokens.status.error.to_draw2d(),
        ),
    ];
    let item_w = (layout.legend_bar.size.x - 24.0).max(60.0) / 3.0;
    for (idx, (text, color)) in entries.iter().enumerate() {
        let x = layout.legend_bar.origin.x + 12.0 + item_w * idx as f32;
        let cy = layout.legend_bar.origin.y + layout.legend_bar.size.y * 0.5;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x + 5.0, cy),
            radius: 3.5,
            fill: *color,
            stroke: transparent_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 14.0, cy - 7.0, (item_w - 18.0).max(20.0), 14.0),
            *text,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }
}

fn push_audition_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ForensicEnfTimelineState,
    tokens: &StudioThemeTokens,
    layout: &TimelineLayout,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.audition_bar,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_mode = state.audition_mode_index.min(2);
    let inner_pad = 6.0;
    let gap = 6.0;
    let pill_w = ((layout.audition_bar.size.x - inner_pad * 2.0 - gap * 2.0) / 3.0).max(24.0);
    let pill_h = (layout.audition_bar.size.y - inner_pad * 2.0).max(16.0);

    let mut mode = 0_u8;
    while mode < 3 {
        let active = mode == active_mode;
        let px = layout.audition_bar.origin.x + inner_pad + (pill_w + gap) * f32::from(mode);
        let py = layout.audition_bar.origin.y + inner_pad;
        let pill_rect = Rect::new(px, py, pill_w, pill_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [5.0; 4],
            fill: if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            stroke: if active {
                tokens.border.focus_ring.to_draw2d()
            } else {
                tokens.border.control_border.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill_rect.origin.x + 8.0,
                pill_rect.origin.y + (pill_h - 14.0).max(0.0) * 0.5,
                (pill_rect.size.x - 16.0).max(12.0),
                14.0,
            ),
            audition_mode_label_zh(mode),
            10.5,
            if active {
                tokens.text.on_accent.to_draw2d()
            } else {
                tokens.text.primary.to_draw2d()
            },
        ));
        mode += 1;
    }
}

#[must_use]
pub fn build_forensic_enf_timeline_commands(
    state: &ForensicEnfTimelineState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, ForensicEnfTimelineRenderStats) {
    if !viewport_w.is_finite() || !viewport_h.is_finite() || viewport_w <= 0.0 || viewport_h <= 0.0
    {
        return (
            Vec::new(),
            ForensicEnfTimelineRenderStats {
                primitive_count: 0,
                rendered_points: 0,
                rendered_pins: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let layout = TimelineLayout::compute(viewport_w, viewport_h);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, tokens, &layout);
    push_verdict_banner(&mut cmds, state, tokens, &layout);
    let (rendered_points, rendered_pins) = push_plot_area(&mut cmds, state, tokens, &layout);
    push_ncc_strip(&mut cmds, state, tokens, &layout);
    push_legend_bar(&mut cmds, tokens, &layout);
    push_audition_bar(&mut cmds, state, tokens, &layout);

    if cmds.len() > FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET {
        cmds.truncate(FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET);
    }

    let stats = ForensicEnfTimelineRenderStats {
        primitive_count: cmds.len(),
        rendered_points,
        rendered_pins,
        within_budget: cmds.len() <= FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET,
    };
    (cmds, stats)
}
