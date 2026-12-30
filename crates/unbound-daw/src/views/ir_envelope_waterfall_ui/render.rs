use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::acoustic_ir_synthesizer::WaterfallSlice;
use unbound_daw_core::convolution_reverb_studio::{ConvolutionReverbProjectState, IrSculptParams};
use unbound_ui::math::{Rect, Vec2};

use crate::views::ir_envelope_waterfall_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::ir_envelope_waterfall_ui::header_and_meters::push_header_and_meters_commands;
use crate::views::ir_envelope_waterfall_ui::state::{
    Draw2dContext, Draw2dRect, IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES, IrCanvasEvent,
    IrCanvasLayoutMetrics, IrCanvasRenderStats, IrCanvasViewMode, IrEnvelopeWaterfallViewState,
    ReverbTelemetrySnapshot,
};
use crate::views::ir_envelope_waterfall_ui::theme_bridge::IrCanvasColors;
use crate::views::ir_envelope_waterfall_ui::waterfall_renderer::push_waterfall_commands;
use crate::views::ir_envelope_waterfall_ui::waveform_envelope_renderer::push_waveform_envelope_commands;
use crate::views::studio_theme::ssot::StudioThemeTokens;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_IR_WATERFALL_ROOT: u64 = canvas_key("daw_ir_envelope_waterfall_root");
pub const KEY_IR_WATERFALL_CANVAS: u64 = canvas_key("daw_ir_envelope_waterfall_canvas");

const NODE_HIT_RADIUS_PX: f32 = 12.0;
const DIVIDER_HIT_HALF_WIDTH_PX: f32 = 10.0;

pub struct IrEnvelopeWaterfallView;

impl IrEnvelopeWaterfallView {
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        project_state: &ConvolutionReverbProjectState,
        slices: &[WaterfallSlice],
        ir_preview_peaks: &[(f32, f32)],
        telemetry: &ReverbTelemetrySnapshot,
        ui_state: &IrEnvelopeWaterfallViewState,
    ) -> usize {
        let stats = Self::render_with_stats(
            ctx,
            rect,
            theme,
            project_state,
            slices,
            ir_preview_peaks,
            telemetry,
            ui_state,
        );
        stats.total_primitives
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        project_state: &ConvolutionReverbProjectState,
        slices: &[WaterfallSlice],
        ir_preview_peaks: &[(f32, f32)],
        telemetry: &ReverbTelemetrySnapshot,
        ui_state: &IrEnvelopeWaterfallViewState,
    ) -> IrCanvasRenderStats {
        let start_len = ctx.len();
        let metrics = IrCanvasLayoutMetrics::compute(rect, ui_state.mode);
        let colors = IrCanvasColors::from_tokens(theme);

        let header_and_meters_primitives = push_header_and_meters_commands(
            project_state,
            telemetry,
            ui_state,
            &metrics,
            &colors,
            ctx,
        );

        let waterfall_primitives = if let Some(wf_rect) = metrics.waterfall_rect {
            push_waterfall_commands(wf_rect, slices, &colors, ctx)
        } else {
            0
        };

        let waveform_envelope_primitives = push_waveform_envelope_commands(
            project_state,
            ir_preview_peaks,
            ui_state,
            &metrics,
            &colors,
            ctx,
        );

        let total_drawn = ctx.len().saturating_sub(start_len);
        let capped_total = if total_drawn > IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES {
            ctx.truncate(start_len + IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES);
            IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES
        } else {
            total_drawn
        };

        IrCanvasRenderStats {
            total_primitives: capped_total,
            header_and_meters_primitives,
            waterfall_primitives,
            waveform_envelope_primitives,
        }
    }

    pub fn handle_pointer_event(
        rect: Draw2dRect,
        pointer_pos: [f32; 2],
        pressed: bool,
        released: bool,
        project_state: &ConvolutionReverbProjectState,
        ui_state: &mut IrEnvelopeWaterfallViewState,
    ) -> Vec<IrCanvasEvent> {
        let mut events = Vec::new();
        let px = pointer_pos[0];
        let py = pointer_pos[1];
        if !px.is_finite() || !py.is_finite() {
            if released {
                ui_state.dragging_node = None;
            }
            return events;
        }

        let metrics = IrCanvasLayoutMetrics::compute(rect, ui_state.mode);

        if released {
            ui_state.dragging_node = None;
            return events;
        }

        if let (Some((is_filter, idx)), Some(plot)) =
            (ui_state.dragging_node, metrics.waveform_plot_rect)
        {
            let (time_norm, value_norm) =
                IrCanvasLayoutMetrics::pos_to_envelope_coords(plot, px, py);
            if is_filter {
                events.push(IrCanvasEvent::DragFilterNode {
                    index: idx,
                    time_norm,
                    value_norm,
                });
            } else {
                events.push(IrCanvasEvent::DragAmpNode {
                    index: idx,
                    time_norm,
                    value_norm,
                });
            }
            return events;
        }

        if let Some(plot) = metrics.waveform_plot_rect
            && rect_contains(plot, px, py)
        {
            ui_state.hovered_node = find_hit_node(plot, px, py, project_state);
        }

        if !pressed {
            return events;
        }

        for (idx, mode) in IrCanvasViewMode::ALL.iter().copied().enumerate() {
            if rect_contains(metrics.mode_tab_rects[idx], px, py) {
                ui_state.mode = mode;
                ui_state.dragging_node = None;
                events.push(IrCanvasEvent::SelectViewMode(mode));
                return events;
            }
        }

        if rect_contains(metrics.reverse_btn_rect, px, py) {
            events.push(IrCanvasEvent::ToggleReverse(!project_state.sculpt.reverse));
            return events;
        }

        if rect_contains(metrics.divider_toggle_rect, px, py) {
            ui_state.show_early_late_divider = !ui_state.show_early_late_divider;
            return events;
        }

        if let Some(slider) = metrics.pre_delay_slider_rect
            && rect_contains(slider, px, py)
        {
            let ms = IrCanvasLayoutMetrics::x_to_pre_delay_ms(slider, px);
            events.push(IrCanvasEvent::AdjustPreDelayMs(ms));
            return events;
        }

        if let Some(remove_btn) = metrics.remove_node_btn_rect
            && rect_contains(remove_btn, px, py)
        {
            if let Some((is_filter, idx)) = ui_state.hovered_node.or(ui_state.dragging_node) {
                events.push(IrCanvasEvent::RemoveEnvelopeNode {
                    is_filter,
                    index: idx,
                });
            } else if project_state.sculpt.amp_envelope.len() > 2 {
                events.push(IrCanvasEvent::RemoveEnvelopeNode {
                    is_filter: false,
                    index: 1,
                });
            } else if project_state.sculpt.filter_envelope.len() > 2 {
                events.push(IrCanvasEvent::RemoveEnvelopeNode {
                    is_filter: true,
                    index: 1,
                });
            }
            return events;
        }

        if let Some(plot) = metrics.waveform_plot_rect
            && rect_contains(plot, px, py)
        {
            if let Some((is_filter, idx)) = find_hit_node(plot, px, py, project_state) {
                ui_state.hovered_node = Some((is_filter, idx));
                ui_state.dragging_node = Some((is_filter, idx));
                let (time_norm, value_norm) =
                    IrCanvasLayoutMetrics::pos_to_envelope_coords(plot, px, py);
                if is_filter {
                    events.push(IrCanvasEvent::DragFilterNode {
                        index: idx,
                        time_norm,
                        value_norm,
                    });
                } else {
                    events.push(IrCanvasEvent::DragAmpNode {
                        index: idx,
                        time_norm,
                        value_norm,
                    });
                }
                return events;
            }

            if ui_state.show_early_late_divider {
                let div_x = IrCanvasLayoutMetrics::early_late_divider_x(
                    plot,
                    project_state.sculpt.early_late_split_ms,
                    ui_state.zoom_time_norm,
                );
                let pill_y_end = plot.origin.y + 26.0;
                let near_line = (px - div_x).abs() <= DIVIDER_HIT_HALF_WIDTH_PX;
                let near_pill = (px - div_x).abs() <= 46.0 && py <= pill_y_end;
                if near_line || near_pill {
                    let ms = IrCanvasLayoutMetrics::x_to_early_late_ms(
                        plot,
                        px,
                        ui_state.zoom_time_norm,
                    );
                    events.push(IrCanvasEvent::MoveEarlyLateSplitMs(ms));
                    return events;
                }
            }

            let (time_norm, value_norm) =
                IrCanvasLayoutMetrics::pos_to_envelope_coords(plot, px, py);
            let amp_val =
                IrSculptParams::sample_envelope(&project_state.sculpt.amp_envelope, time_norm);
            let filter_val =
                IrSculptParams::sample_envelope(&project_state.sculpt.filter_envelope, time_norm);
            let is_filter = (value_norm - filter_val).abs() < (value_norm - amp_val).abs();
            events.push(IrCanvasEvent::AddEnvelopeNode {
                is_filter,
                time_norm,
                value_norm,
            });
        }

        events
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_ir_envelope_waterfall_view(
    theme: &StudioThemeTokens,
    project_state: &ConvolutionReverbProjectState,
    slices: &[WaterfallSlice],
    ir_preview_peaks: &[(f32, f32)],
    telemetry: &ReverbTelemetrySnapshot,
    ui_state: &IrEnvelopeWaterfallViewState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> IrCanvasRenderStats {
    let rect = Rect::new(0.0, 0.0, width_px.max(480.0), height_px.max(360.0));
    let colors = IrCanvasColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = IrEnvelopeWaterfallView::render_with_stats(
        &mut cmds,
        rect,
        theme,
        project_state,
        slices,
        ir_preview_peaks,
        telemetry,
        ui_state,
    );

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_IR_WATERFALL_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_IR_WATERFALL_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_IR_WATERFALL_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_IR_WATERFALL_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

#[must_use]
fn find_hit_node(
    plot: Rect,
    px: f32,
    py: f32,
    project_state: &ConvolutionReverbProjectState,
) -> Option<(bool, usize)> {
    let mut best: Option<(bool, usize, f32)> = None;
    let max_dist_sq = NODE_HIT_RADIUS_PX * NODE_HIT_RADIUS_PX;

    for (idx, &node) in project_state.sculpt.amp_envelope.iter().enumerate() {
        let pos = IrCanvasLayoutMetrics::envelope_node_pos(plot, node);
        let dx = px - pos[0];
        let dy = py - pos[1];
        let d2 = dx * dx + dy * dy;
        if d2 <= max_dist_sq && best.is_none_or(|(_, _, bd)| d2 < bd) {
            best = Some((false, idx, d2));
        }
    }

    for (idx, &node) in project_state.sculpt.filter_envelope.iter().enumerate() {
        let pos = IrCanvasLayoutMetrics::envelope_node_pos(plot, node);
        let dx = px - pos[0];
        let dy = py - pos[1];
        let d2 = dx * dx + dy * dy;
        if d2 <= max_dist_sq && best.is_none_or(|(_, _, bd)| d2 < bd) {
            best = Some((true, idx, d2));
        }
    }

    best.map(|(is_filter, idx, _)| (is_filter, idx))
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
