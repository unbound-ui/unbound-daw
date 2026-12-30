use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, EnvelopeNode, IrSculptParams, MAX_PRE_DELAY_MS,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ir_envelope_waterfall_ui::copy::{
    COPY_AMP_ENVELOPE_LEGEND, COPY_BTN_REMOVE_NODE, COPY_CHANNEL_LEFT, COPY_CHANNEL_RIGHT,
    COPY_EARLY_REFLECTION_ZONE, COPY_EMPTY_WAVEFORM_HINT, COPY_FILTER_ENVELOPE_LEGEND,
    COPY_LATE_REVERB_ZONE, COPY_WAVEFORM_HEADING, format_duration_ms, format_early_late_badge,
    format_pre_delay_readout,
};
use crate::views::ir_envelope_waterfall_ui::state::{
    IrCanvasLayoutMetrics, IrEnvelopeWaterfallViewState, MAX_WAVEFORM_ENVELOPE_PRIMITIVES,
};
use crate::views::ir_envelope_waterfall_ui::theme_bridge::IrCanvasColors;

const MAX_WAVEFORM_BINS: usize = 84;
const ENVELOPE_CURVE_SAMPLES: usize = 48;

pub fn push_waveform_envelope_commands(
    project_state: &ConvolutionReverbProjectState,
    ir_preview_peaks: &[(f32, f32)],
    ui_state: &IrEnvelopeWaterfallViewState,
    metrics: &IrCanvasLayoutMetrics,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let (Some(card), Some(toolbar), Some(slider), Some(remove_btn), Some(plot)) = (
        metrics.waveform_rect,
        metrics.waveform_toolbar_rect,
        metrics.pre_delay_slider_rect,
        metrics.remove_node_btn_rect,
        metrics.waveform_plot_rect,
    ) else {
        return 0;
    };

    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: IrCanvasColors::draw2d(colors.panel_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_waveform_toolbar(
        project_state,
        ui_state,
        toolbar,
        slider,
        remove_btn,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: IrCanvasColors::draw2d(colors.plot_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_zones_and_grid(project_state, ui_state, plot, colors, cmds);
    push_stereo_waveform(
        ir_preview_peaks,
        project_state.sculpt.reverse,
        plot,
        colors,
        cmds,
    );
    push_envelope_overlay(
        &project_state.sculpt.filter_envelope,
        true,
        ui_state,
        plot,
        colors,
        cmds,
    );
    push_envelope_overlay(
        &project_state.sculpt.amp_envelope,
        false,
        ui_state,
        plot,
        colors,
        cmds,
    );

    if ui_state.show_early_late_divider {
        push_early_late_divider(
            project_state.sculpt.early_late_split_ms,
            ui_state.zoom_time_norm,
            plot,
            colors,
            cmds,
        );
    }

    let count = cmds.len().saturating_sub(start_len);
    if count > MAX_WAVEFORM_ENVELOPE_PRIMITIVES {
        cmds.truncate(start_len + MAX_WAVEFORM_ENVELOPE_PRIMITIVES);
        MAX_WAVEFORM_ENVELOPE_PRIMITIVES
    } else {
        count
    }
}

fn push_waveform_toolbar(
    project_state: &ConvolutionReverbProjectState,
    ui_state: &IrEnvelopeWaterfallViewState,
    toolbar: Rect,
    slider: Rect,
    remove_btn: Rect,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(toolbar.origin.x, toolbar.origin.y + 6.0, 196.0, 18.0),
        COPY_WAVEFORM_HEADING,
        11.5,
        IrCanvasColors::draw2d(colors.text_primary),
    ));

    let legend_x = toolbar.origin.x + 198.0;
    if legend_x + 140.0 < slider.origin.x {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(legend_x + 5.0, toolbar.origin.y + 15.0),
            radius: 4.0,
            fill: IrCanvasColors::draw2d(colors.amp_envelope_node),
            stroke: IrCanvasColors::draw2d(colors.amp_envelope_line),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(legend_x + 13.0, toolbar.origin.y + 8.0, 56.0, 14.0),
            COPY_AMP_ENVELOPE_LEGEND,
            9.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(legend_x + 76.0, toolbar.origin.y + 15.0),
            radius: 4.0,
            fill: IrCanvasColors::draw2d(colors.filter_envelope_node),
            stroke: IrCanvasColors::draw2d(colors.filter_envelope_line),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(legend_x + 84.0, toolbar.origin.y + 8.0, 56.0, 14.0),
            COPY_FILTER_ENVELOPE_LEGEND,
            9.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: slider,
        radii: [5.0; 4],
        fill: IrCanvasColors::draw2d(colors.card_bg),
        stroke: IrCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let thumb_x =
        IrCanvasLayoutMetrics::pre_delay_handle_x(slider, project_state.sculpt.pre_delay_ms);
    let fill_w = (thumb_x - slider.origin.x).clamp(4.0, slider.size.x);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slider.origin.x, slider.origin.y, fill_w, slider.size.y),
        radii: [5.0; 4],
        fill: IrCanvasColors::draw2d(colors.accent_soft),
        stroke: IrCanvasColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(thumb_x, slider.origin.y + 2.0),
        end: Vec2::new(thumb_x, slider.origin.y + slider.size.y - 2.0),
        color: IrCanvasColors::draw2d(colors.accent_primary),
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            slider.origin.x + 8.0,
            slider.origin.y + 4.0,
            slider.size.x - 16.0,
            14.0,
        ),
        format_pre_delay_readout(project_state.sculpt.pre_delay_ms),
        9.5,
        IrCanvasColors::draw2d(colors.text_primary),
    ));

    let can_remove = ui_state.hovered_node.is_some() || ui_state.dragging_node.is_some();
    let btn_fill = if can_remove {
        colors.card_bg
    } else {
        colors.panel_bg
    };
    let btn_text = if can_remove {
        colors.text_primary
    } else {
        colors.text_disabled
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: remove_btn,
        radii: [5.0; 4],
        fill: IrCanvasColors::draw2d(btn_fill),
        stroke: IrCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            remove_btn.origin.x + 8.0,
            remove_btn.origin.y + 5.0,
            remove_btn.size.x - 16.0,
            14.0,
        ),
        COPY_BTN_REMOVE_NODE,
        9.5,
        IrCanvasColors::draw2d(btn_text),
    ));
}

fn push_zones_and_grid(
    project_state: &ConvolutionReverbProjectState,
    ui_state: &IrEnvelopeWaterfallViewState,
    plot: Rect,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let total_ms = IrCanvasLayoutMetrics::total_visible_ms(ui_state.zoom_time_norm).max(250.0);
    let pre_delay_norm = (project_state
        .sculpt
        .pre_delay_ms
        .clamp(0.0, MAX_PRE_DELAY_MS)
        / total_ms)
        .clamp(0.0, 0.45) as f32;
    if pre_delay_norm > 0.005 {
        let pre_w = plot.size.x * pre_delay_norm;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(plot.origin.x, plot.origin.y, pre_w, plot.size.y),
            fill: IrCanvasColors::draw2d(colors.pre_delay_tint),
            stroke: IrCanvasColors::draw2d(colors.status_warning),
            stroke_width: 0.0,
            opacity: 0.42,
        });
    }

    if ui_state.show_early_late_divider {
        let div_x = IrCanvasLayoutMetrics::early_late_divider_x(
            plot,
            project_state.sculpt.early_late_split_ms,
            ui_state.zoom_time_norm,
        );
        let early_w = (div_x - plot.origin.x).clamp(0.0, plot.size.x);
        if early_w > 2.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(plot.origin.x, plot.origin.y, early_w, plot.size.y),
                fill: IrCanvasColors::draw2d(colors.early_zone_tint),
                stroke: IrCanvasColors::draw2d(colors.early_zone_tint),
                stroke_width: 0.0,
                opacity: 0.22,
            });
        }
    }

    let mid_y = plot.origin.y + plot.size.y * 0.5;
    let left_center_y = plot.origin.y + plot.size.y * 0.26;
    let right_center_y = plot.origin.y + plot.size.y * 0.74;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, mid_y),
        end: Vec2::new(plot.origin.x + plot.size.x, mid_y),
        color: IrCanvasColors::draw2d(colors.border_subtle),
        width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, left_center_y),
        end: Vec2::new(plot.origin.x + plot.size.x, left_center_y),
        color: IrCanvasColors::draw2d(colors.grid_minor),
        width: 1.0,
        opacity: 0.45,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, right_center_y),
        end: Vec2::new(plot.origin.x + plot.size.x, right_center_y),
        color: IrCanvasColors::draw2d(colors.grid_minor),
        width: 1.0,
        opacity: 0.45,
    });

    for step in 1..=5 {
        let frac = (step as f32) / 5.0;
        let gx = plot.origin.x + plot.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y),
            end: Vec2::new(gx, plot.origin.y + plot.size.y),
            color: IrCanvasColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.4,
        });
        let ms = total_ms * f64::from(frac);
        cmds.push(Draw2dCommand::text(
            Rect::new(gx - 42.0, plot.origin.y + plot.size.y - 15.0, 40.0, 12.0),
            format_duration_ms(ms),
            8.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 8.0, plot.origin.y + 6.0, 44.0, 14.0),
        COPY_CHANNEL_LEFT,
        9.0,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 8.0, mid_y + 6.0, 44.0, 14.0),
        COPY_CHANNEL_RIGHT,
        9.0,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
}

fn push_stereo_waveform(
    peaks: &[(f32, f32)],
    reversed: bool,
    plot: Rect,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if peaks.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x * 0.5 - 64.0,
                plot.origin.y + plot.size.y * 0.5 - 8.0,
                128.0,
                16.0,
            ),
            COPY_EMPTY_WAVEFORM_HINT,
            10.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    let bin_count = peaks.len().min(MAX_WAVEFORM_BINS);
    let left_cy = plot.origin.y + plot.size.y * 0.26;
    let right_cy = plot.origin.y + plot.size.y * 0.74;
    let half_lane = (plot.size.y * 0.20).max(10.0);
    let denom = bin_count.saturating_sub(1).max(1) as f32;

    for i in 0..bin_count {
        let src_i = (i * peaks.len()) / bin_count;
        let idx = if reversed {
            peaks.len().saturating_sub(1).saturating_sub(src_i)
        } else {
            src_i
        };
        let (pk_l, pk_r) = peaks.get(idx).copied().unwrap_or((0.0, 0.0));
        let amp_l = if pk_l.is_finite() {
            pk_l.clamp(0.0, 1.0) * half_lane
        } else {
            0.0
        };
        let amp_r = if pk_r.is_finite() {
            pk_r.clamp(0.0, 1.0) * half_lane
        } else {
            0.0
        };
        let x = plot.origin.x + ((i as f32) / denom) * plot.size.x;
        let bar_w = (plot.size.x / (bin_count as f32) * 0.65).clamp(1.5, 4.0);

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, left_cy - amp_l.max(1.0)),
            end: Vec2::new(x, left_cy + amp_l.max(1.0)),
            color: IrCanvasColors::draw2d(colors.waveform_left_fill),
            width: bar_w,
            opacity: 0.82,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, right_cy - amp_r.max(1.0)),
            end: Vec2::new(x, right_cy + amp_r.max(1.0)),
            color: IrCanvasColors::draw2d(colors.waveform_right_fill),
            width: bar_w,
            opacity: 0.82,
        });
    }
}

fn push_envelope_overlay(
    nodes: &[EnvelopeNode],
    is_filter: bool,
    ui_state: &IrEnvelopeWaterfallViewState,
    plot: Rect,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if nodes.is_empty() {
        return;
    }

    let line_color = if is_filter {
        colors.filter_envelope_line
    } else {
        colors.amp_envelope_line
    };
    let node_color = if is_filter {
        colors.filter_envelope_node
    } else {
        colors.amp_envelope_node
    };

    let mut curve_points = Vec::with_capacity(ENVELOPE_CURVE_SAMPLES + 1);
    for step in 0..=ENVELOPE_CURVE_SAMPLES {
        let t = (step as f64) / (ENVELOPE_CURVE_SAMPLES as f64);
        let v = IrSculptParams::sample_envelope(nodes, t);
        let pos = IrCanvasLayoutMetrics::envelope_node_pos(plot, EnvelopeNode::new(t, v, 0.0));
        curve_points.push(Vec2::new(pos[0], pos[1]));
    }

    if !is_filter {
        let mut area = Vec::with_capacity(curve_points.len() + 2);
        area.push(Vec2::new(plot.origin.x, plot.origin.y + plot.size.y - 12.0));
        area.extend_from_slice(&curve_points);
        area.push(Vec2::new(
            plot.origin.x + plot.size.x,
            plot.origin.y + plot.size.y - 12.0,
        ));
        cmds.push(Draw2dCommand::FillPolygon {
            points: area,
            color: line_color.with_alpha(38).to_rgba_array(),
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Polyline {
        points: curve_points,
        color: IrCanvasColors::draw2d(line_color),
        width: if is_filter { 1.8 } else { 2.4 },
        closed: false,
        opacity: 0.96,
    });

    for (idx, &node) in nodes.iter().enumerate() {
        let pos = IrCanvasLayoutMetrics::envelope_node_pos(plot, node);
        let center = Vec2::new(pos[0], pos[1]);
        let is_drag = ui_state.dragging_node == Some((is_filter, idx));
        let is_hover = ui_state.hovered_node == Some((is_filter, idx));

        if is_drag || is_hover {
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: if is_drag { 9.5 } else { 8.0 },
                fill: IrCanvasColors::draw2d(colors.focus_ring.with_alpha(72)),
                stroke: IrCanvasColors::draw2d(colors.focus_ring),
                stroke_width: 1.2,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: if is_filter { 4.8 } else { 5.4 },
            fill: IrCanvasColors::draw2d(node_color),
            stroke: IrCanvasColors::draw2d(colors.canvas_bg),
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }
}

fn push_early_late_divider(
    split_ms: f64,
    zoom_time_norm: f32,
    plot: Rect,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let div_x = IrCanvasLayoutMetrics::early_late_divider_x(plot, split_ms, zoom_time_norm);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(div_x, plot.origin.y),
        end: Vec2::new(div_x, plot.origin.y + plot.size.y),
        color: IrCanvasColors::draw2d(colors.early_late_divider),
        width: 2.0,
        opacity: 0.95,
    });

    let pill_w = 88.0;
    let pill_x = (div_x - pill_w * 0.5).clamp(
        plot.origin.x + 4.0,
        (plot.origin.x + plot.size.x - pill_w - 4.0).max(plot.origin.x + 4.0),
    );
    let pill_rect = Rect::new(pill_x, plot.origin.y + 4.0, pill_w, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pill_rect,
        radii: [5.0; 4],
        fill: IrCanvasColors::draw2d(colors.early_late_divider),
        stroke: IrCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 6.0,
            pill_rect.origin.y + 3.0,
            pill_w - 12.0,
            14.0,
        ),
        format_early_late_badge(split_ms),
        9.0,
        IrCanvasColors::draw2d(colors.text_on_accent),
    ));

    if div_x - plot.origin.x > 64.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + 8.0,
                plot.origin.y + plot.size.y - 16.0,
                56.0,
                12.0,
            ),
            COPY_EARLY_REFLECTION_ZONE,
            8.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }
    if plot.origin.x + plot.size.x - div_x > 74.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(div_x + 8.0, plot.origin.y + plot.size.y - 16.0, 56.0, 12.0),
            COPY_LATE_REVERB_ZONE,
            8.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }
}
