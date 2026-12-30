use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::articulation_lane_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_ACTIVE_LAYER_PREFIX, COPY_ARTICULATION_ATTRIBUTE,
    COPY_ARTICULATION_DIRECTION, COPY_CC1_LABEL, COPY_CC11_LABEL, COPY_CLAMP_WARNING_BADGE,
    COPY_DYNAMIC_RULER_TITLE, COPY_DYNAMICS_HEADING, COPY_FILTER_ALL_GROUPS,
    COPY_LEGATO_OVERLAP_TAG, COPY_MODE_ARTICULATION, COPY_MODE_DYNAMICS, COPY_MODE_LINKED,
    COPY_SWIMLANE_HEADING, COPY_TOGGLE_LOOKAHEAD, COPY_TOOLTIP_CLAMP_ALERT, COPY_TOOLTIP_LOOKAHEAD,
    COPY_TOOLTIP_TITLE, COPY_TOOLTIP_TRIGGER, format_bar_label, format_clamped_readout,
    format_dynamic_zone_readout, format_footer_summary, format_group_header, format_lookahead_ms,
    format_quantize_badge, format_trigger_summary, format_zoom_badge,
};
use crate::views::articulation_lane_canvas_ui::state::{
    ARTICULATION_LANE_MAX_PRIMITIVES, ArticulationKind, ArticulationLaneCanvasState,
    ArticulationLaneEvent, ArticulationLaneLayoutMetrics, ArticulationLaneMode,
    ArticulationLaneRenderStats, ArticulationSpanVm, DEFAULT_TICKS_PER_BAR, DragTarget,
    Draw2dContext, Draw2dRect, DynamicCurveLayer, DynamicCurvePointVm,
    MAX_DYNAMIC_CURVE_PRIMITIVES, MAX_SWIMLANES_PRIMITIVES, MAX_TOOLBAR_PRIMITIVES,
};
use crate::views::articulation_lane_canvas_ui::theme::ArticulationLaneColors;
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

pub const KEY_ARTICULATION_LANE_ROOT: u64 = canvas_key("daw_articulation_lane_canvas_root");
pub const KEY_ARTICULATION_LANE_CANVAS: u64 = canvas_key("daw_articulation_lane_canvas_draw");

const NODE_HIT_RADIUS_PX: f32 = 11.0;
const EDGE_HIT_HALF_WIDTH_PX: f32 = 8.0;

const DYNAMIC_BANDS: [(u8, u8, &str); 5] = [
    (0, 26, "pp"),
    (26, 52, "mp"),
    (52, 78, "mf"),
    (78, 104, "f"),
    (104, 127, "ff"),
];

pub struct ArticulationLaneCanvasView;

impl ArticulationLaneCanvasView {
    pub fn render(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ArticulationLaneCanvasState,
    ) -> usize {
        Self::render_with_stats(ctx, rect, theme, state).total_primitives
    }

    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ArticulationLaneCanvasState,
    ) -> ArticulationLaneRenderStats {
        let start_len = ctx.len();
        let metrics = ArticulationLaneLayoutMetrics::compute(rect, state);
        let colors = ArticulationLaneColors::from_tokens(theme);

        let toolbar_primitives = push_toolbar_and_footer_commands(state, &metrics, &colors, ctx);
        let swimlanes_primitives = push_swimlanes_commands(state, &metrics, &colors, ctx);
        let dynamic_curve_primitives = push_dynamic_curves_commands(state, &metrics, &colors, ctx);

        let total_drawn = ctx.len().saturating_sub(start_len);
        let capped_total = if total_drawn > ARTICULATION_LANE_MAX_PRIMITIVES {
            ctx.truncate(start_len + ARTICULATION_LANE_MAX_PRIMITIVES);
            ARTICULATION_LANE_MAX_PRIMITIVES
        } else {
            total_drawn
        };

        ArticulationLaneRenderStats {
            total_primitives: capped_total,
            toolbar_primitives,
            swimlanes_primitives,
            dynamic_curve_primitives,
        }
    }

    pub fn handle_pointer_event(
        rect: Draw2dRect,
        pointer_pos: [f32; 2],
        pressed: bool,
        released: bool,
        state: &mut ArticulationLaneCanvasState,
    ) -> Vec<ArticulationLaneEvent> {
        let mut events = Vec::new();
        let px = pointer_pos[0];
        let py = pointer_pos[1];
        if !px.is_finite() || !py.is_finite() {
            if released {
                state.dragging = None;
            }
            return events;
        }

        let metrics = ArticulationLaneLayoutMetrics::compute(rect, state);

        if released {
            state.dragging = None;
            return events;
        }

        if let Some(drag) = state.dragging {
            match drag {
                DragTarget::ArticulationStart(span_id) => {
                    if let Some(plot) = metrics.swimlanes_plot_rect {
                        let tick = ArticulationLaneLayoutMetrics::x_to_tick(
                            plot,
                            px,
                            state.visible_start_tick,
                            state.visible_end_tick,
                        );
                        events.push(ArticulationLaneEvent::DragArticulationBoundary {
                            span_id,
                            is_end: false,
                            tick,
                        });
                    }
                    return events;
                }
                DragTarget::ArticulationEnd(span_id) => {
                    if let Some(plot) = metrics.swimlanes_plot_rect {
                        let tick = ArticulationLaneLayoutMetrics::x_to_tick(
                            plot,
                            px,
                            state.visible_start_tick,
                            state.visible_end_tick,
                        );
                        events.push(ArticulationLaneEvent::DragArticulationBoundary {
                            span_id,
                            is_end: true,
                            tick,
                        });
                    }
                    return events;
                }
                DragTarget::DynamicNode { layer, index } => {
                    if let Some(plot) = metrics.dynamics_plot_rect {
                        let tick = ArticulationLaneLayoutMetrics::x_to_tick(
                            plot,
                            px,
                            state.visible_start_tick,
                            state.visible_end_tick,
                        );
                        let value = ArticulationLaneLayoutMetrics::y_to_cc_value(plot, py);
                        events.push(ArticulationLaneEvent::DragDynamicNode {
                            layer,
                            index,
                            tick,
                            value,
                        });
                    }
                    return events;
                }
            }
        }

        if !pressed {
            if let Some((span_id, _)) = hit_test_span(&metrics, state, px, py) {
                state.hovered_span_id = Some(span_id);
            }
            return events;
        }

        for (idx, mode) in ArticulationLaneMode::ALL.iter().copied().enumerate() {
            if rect_contains(metrics.mode_pill_rects[idx], px, py) {
                events.push(ArticulationLaneEvent::SelectLaneMode(mode));
                return events;
            }
        }

        if rect_contains(metrics.filter_all_rect, px, py) {
            events.push(ArticulationLaneEvent::SetGroupFilter(None));
            return events;
        }

        for &(group_id, chip_rect) in &metrics.filter_group_rects {
            if rect_contains(chip_rect, px, py) {
                let next = if state.group_filter == Some(group_id) {
                    None
                } else {
                    Some(group_id)
                };
                events.push(ArticulationLaneEvent::SetGroupFilter(next));
                return events;
            }
        }

        if rect_contains(metrics.lookahead_toggle_rect, px, py) {
            events.push(ArticulationLaneEvent::ToggleLookaheadMarkers(
                !state.show_lookahead_markers,
            ));
            return events;
        }

        if rect_contains(metrics.quantize_badge_rect, px, py) {
            events.push(ArticulationLaneEvent::CycleQuantizeGrid);
            return events;
        }

        if rect_contains(metrics.zoom_badge_rect, px, py) {
            let next_zoom = if state.zoom >= 2.0 {
                0.5
            } else {
                (state.zoom + 0.5).min(2.0)
            };
            events.push(ArticulationLaneEvent::SetZoom(next_zoom));
            return events;
        }

        for &(group_id, hdr_rect, _) in &metrics.group_row_rects {
            if rect_contains(hdr_rect, px, py) {
                events.push(ArticulationLaneEvent::ToggleGroupCollapse(group_id));
                return events;
            }
        }

        if let Some(cc1_rect) = metrics.cc1_toggle_rect
            && rect_contains(cc1_rect, px, py)
        {
            events.push(ArticulationLaneEvent::SelectDynamicLayer(
                DynamicCurveLayer::Cc1Modulation,
            ));
            return events;
        }

        if let Some(cc11_rect) = metrics.cc11_toggle_rect
            && rect_contains(cc11_rect, px, py)
        {
            events.push(ArticulationLaneEvent::SelectDynamicLayer(
                DynamicCurveLayer::Cc11Expression,
            ));
            return events;
        }

        if let Some((span_id, edge_drag)) = hit_test_span(&metrics, state, px, py) {
            events.push(ArticulationLaneEvent::SelectArticulation(Some(span_id)));
            if let Some(is_end) = edge_drag {
                state.dragging = Some(if is_end {
                    DragTarget::ArticulationEnd(span_id)
                } else {
                    DragTarget::ArticulationStart(span_id)
                });
            }
            return events;
        }

        if let Some(plot) = metrics.dynamics_plot_rect
            && rect_contains(plot, px, py)
        {
            if let Some((layer, index)) = hit_test_dynamic_node(plot, state, px, py) {
                state.selected_dynamic_node = Some((layer, index));
                state.dragging = Some(DragTarget::DynamicNode { layer, index });
                let tick = ArticulationLaneLayoutMetrics::x_to_tick(
                    plot,
                    px,
                    state.visible_start_tick,
                    state.visible_end_tick,
                );
                let value = ArticulationLaneLayoutMetrics::y_to_cc_value(plot, py);
                events.push(ArticulationLaneEvent::DragDynamicNode {
                    layer,
                    index,
                    tick,
                    value,
                });
                return events;
            }

            let tick = ArticulationLaneLayoutMetrics::x_to_tick(
                plot,
                px,
                state.visible_start_tick,
                state.visible_end_tick,
            );
            let value = ArticulationLaneLayoutMetrics::y_to_cc_value(plot, py);
            events.push(ArticulationLaneEvent::AddDynamicNode {
                layer: state.active_dynamic_layer,
                tick,
                value,
            });
            return events;
        }

        events
    }
}

pub fn build_articulation_lane_canvas_view(
    theme: &StudioThemeTokens,
    state: &ArticulationLaneCanvasState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> ArticulationLaneRenderStats {
    let rect = Rect::new(0.0, 0.0, width_px.max(480.0), height_px.max(320.0));
    let colors = ArticulationLaneColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = ArticulationLaneCanvasView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ARTICULATION_LANE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ARTICULATION_LANE_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ARTICULATION_LANE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ARTICULATION_LANE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

fn push_toolbar_and_footer_commands(
    state: &ArticulationLaneCanvasState,
    metrics: &ArticulationLaneLayoutMetrics,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.root_rect,
        radii: [10.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.canvas_bg),
        stroke: ArticulationLaneColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.toolbar_rect,
        radii: [8.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.header_bg),
        stroke: ArticulationLaneColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.map_badge_rect,
        radii: [6.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.lcd_bg),
        stroke: ArticulationLaneColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.map_badge_rect.origin.x + 8.0,
            metrics.map_badge_rect.origin.y + 6.0,
            (metrics.map_badge_rect.size.x - 16.0).max(40.0),
            16.0,
        ),
        state.map_name.clone(),
        11.0,
        ArticulationLaneColors::draw2d(colors.lcd_digits),
    ));

    let mode_labels = [
        (
            ArticulationLaneMode::ArticulationOnly,
            COPY_MODE_ARTICULATION,
        ),
        (ArticulationLaneMode::DynamicsOnly, COPY_MODE_DYNAMICS),
        (ArticulationLaneMode::LinkedOverlay, COPY_MODE_LINKED),
    ];
    for (idx, (mode, label)) in mode_labels.iter().copied().enumerate() {
        push_pill(
            metrics.mode_pill_rects[idx],
            label,
            state.mode == mode,
            colors,
            cmds,
        );
    }

    push_pill(
        metrics.filter_all_rect,
        COPY_FILTER_ALL_GROUPS,
        state.group_filter.is_none(),
        colors,
        cmds,
    );

    for &(group_id, chip_rect) in &metrics.filter_group_rects {
        let active = state.group_filter == Some(group_id);
        let label = format!("组{}", usize::from(group_id) + 1);
        push_pill(chip_rect, &label, active, colors, cmds);
    }

    push_pill(
        metrics.lookahead_toggle_rect,
        COPY_TOGGLE_LOOKAHEAD,
        state.show_lookahead_markers,
        colors,
        cmds,
    );

    push_status_badge(
        metrics.quantize_badge_rect,
        &format_quantize_badge(state.quantize_divisor),
        colors.card_bg,
        colors.border_strong,
        colors.text_primary,
        cmds,
    );

    push_status_badge(
        metrics.zoom_badge_rect,
        &format_zoom_badge(state.zoom),
        colors.card_bg,
        colors.border_strong,
        colors.text_primary,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.footer_rect,
        radii: [6.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.panel_bg),
        stroke: ArticulationLaneColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let dir_count = state
        .spans
        .iter()
        .filter(|s| s.kind == ArticulationKind::Direction)
        .count();
    let attr_count = state
        .spans
        .iter()
        .filter(|s| s.kind == ArticulationKind::Attribute)
        .count();
    let summary = format_footer_summary(
        state.visible_groups().len(),
        dir_count,
        attr_count,
        state.cc1_points.len(),
        state.cc11_points.len(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.footer_rect.origin.x + 12.0,
            metrics.footer_rect.origin.y + 6.0,
            (metrics.footer_rect.size.x - 240.0).max(160.0),
            15.0,
        ),
        summary,
        10.0,
        ArticulationLaneColors::draw2d(colors.text_secondary),
    ));

    let clamped_count = state.clamped_warning_count();
    let clamp_text = format_clamped_readout(clamped_count);
    let clamp_color = if clamped_count > 0 {
        colors.clamp_warning
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.footer_rect.origin.x + metrics.footer_rect.size.x - 220.0,
            metrics.footer_rect.origin.y + 6.0,
            208.0,
            15.0,
        ),
        clamp_text,
        10.0,
        ArticulationLaneColors::draw2d(clamp_color),
    ));

    let count = cmds.len().saturating_sub(start_len);
    if count > MAX_TOOLBAR_PRIMITIVES {
        cmds.truncate(start_len + MAX_TOOLBAR_PRIMITIVES);
        MAX_TOOLBAR_PRIMITIVES
    } else {
        count
    }
}

fn push_swimlanes_commands(
    state: &ArticulationLaneCanvasState,
    metrics: &ArticulationLaneLayoutMetrics,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let (Some(outer), Some(header), Some(plot)) = (
        metrics.swimlanes_outer_rect,
        metrics.swimlanes_header_rect,
        metrics.swimlanes_plot_rect,
    ) else {
        return 0;
    };

    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: outer,
        radii: [8.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.panel_bg),
        stroke: ArticulationLaneColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: header,
        fill: ArticulationLaneColors::draw2d(colors.card_bg),
        stroke: ArticulationLaneColors::draw2d(colors.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            header.origin.x + 10.0,
            header.origin.y + 5.0,
            header.size.x - 20.0,
            15.0,
        ),
        COPY_SWIMLANE_HEADING,
        10.5,
        ArticulationLaneColors::draw2d(colors.text_primary),
    ));

    let ruler_rect = Rect::new(plot.origin.x, outer.origin.y, plot.size.x, 24.0);
    cmds.push(Draw2dCommand::Rect {
        rect: ruler_rect,
        fill: ArticulationLaneColors::draw2d(colors.header_bg),
        stroke: ArticulationLaneColors::draw2d(colors.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_bar_grid(
        plot,
        Some(ruler_rect),
        state.visible_start_tick,
        state.visible_end_tick,
        colors,
        cmds,
    );

    let dense_mode = state.spans.len() > 24;
    let mut active_tooltip: Option<(&ArticulationSpanVm, Rect)> = None;

    for (row_idx, &(group_id, hdr_row, plot_row)) in metrics.group_row_rects.iter().enumerate() {
        let Some(group) = state.groups.iter().find(|g| g.group_id == group_id) else {
            continue;
        };
        let swatch = colors.group_swatch(group.color_index);

        let row_bg = if row_idx % 2 == 0 {
            colors.panel_bg
        } else {
            colors.canvas_bg
        };
        cmds.push(Draw2dCommand::Rect {
            rect: plot_row,
            fill: ArticulationLaneColors::draw2d(row_bg),
            stroke: ArticulationLaneColors::draw2d(colors.divider),
            stroke_width: 1.0,
            opacity: 0.72,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: hdr_row,
            fill: ArticulationLaneColors::draw2d(colors.card_bg),
            stroke: ArticulationLaneColors::draw2d(colors.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                hdr_row.origin.x,
                hdr_row.origin.y + 2.0,
                4.0,
                hdr_row.size.y - 4.0,
            ),
            fill: swatch.accent_bar_draw2d(),
            stroke: swatch.accent_bar_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                hdr_row.origin.x + 10.0,
                hdr_row.origin.y + (hdr_row.size.y * 0.5 - 8.0).max(3.0),
                (hdr_row.size.x - 16.0).max(40.0),
                16.0,
            ),
            format_group_header(group.group_id, &group.name, group.collapsed),
            10.5,
            ArticulationLaneColors::draw2d(colors.text_primary),
        ));

        if group.collapsed {
            continue;
        }

        let row_spans: Vec<&ArticulationSpanVm> = state
            .spans
            .iter()
            .filter(|s| s.group_id == group_id)
            .collect();

        let stride = if row_spans.len() > 28 {
            (row_spans.len() / 28).max(1)
        } else {
            1
        };

        for (span_idx, span) in row_spans.iter().copied().enumerate() {
            if span_idx % stride != 0 {
                continue;
            }
            if cmds.len().saturating_sub(start_len) + 18 >= MAX_SWIMLANES_PRIMITIVES {
                break;
            }

            let selected = state.selected_span_ids.contains(&span.id);
            let hovered = state.hovered_span_id == Some(span.id);

            let x0 = ArticulationLaneLayoutMetrics::tick_to_x(
                plot_row,
                span.start_tick,
                state.visible_start_tick,
                state.visible_end_tick,
            );
            let x1 = ArticulationLaneLayoutMetrics::tick_to_x(
                plot_row,
                span.end_tick,
                state.visible_start_tick,
                state.visible_end_tick,
            );

            if state.show_lookahead_markers && span.lookahead_ticks > 0 {
                let pre_tick = span.start_tick.saturating_sub(span.lookahead_ticks);
                let pre_x = ArticulationLaneLayoutMetrics::tick_to_x(
                    plot_row,
                    pre_tick,
                    state.visible_start_tick,
                    state.visible_end_tick,
                );
                let marker_y = plot_row.origin.y + plot_row.size.y * 0.5;
                let line_color = if span.is_clamped {
                    colors.clamp_warning
                } else {
                    colors.lookahead_ruler
                };

                if span.is_clamped {
                    let warn_w = (x0 - plot_row.origin.x).clamp(10.0, 56.0);
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(
                            plot_row.origin.x + 1.0,
                            plot_row.origin.y + 4.0,
                            warn_w,
                            (plot_row.size.y - 8.0).max(12.0),
                        ),
                        fill: ArticulationLaneColors::draw2d(colors.clamp_warning_soft),
                        stroke: ArticulationLaneColors::draw2d(colors.clamp_error),
                        stroke_width: 1.0,
                        opacity: 0.9,
                    });
                    cmds.push(Draw2dCommand::Line {
                        start: Vec2::new(plot_row.origin.x + 2.0, plot_row.origin.y + 3.0),
                        end: Vec2::new(
                            plot_row.origin.x + 2.0,
                            plot_row.origin.y + plot_row.size.y - 3.0,
                        ),
                        color: ArticulationLaneColors::draw2d(colors.clamp_error),
                        width: 2.5,
                        opacity: 1.0,
                    });
                }

                push_dashed_horizontal_line(
                    pre_x.min(x0),
                    x0,
                    marker_y,
                    line_color,
                    if dense_mode { 1 } else { 4 },
                    cmds,
                );

                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(pre_x, marker_y - 7.0),
                    end: Vec2::new(pre_x, marker_y + 7.0),
                    color: ArticulationLaneColors::draw2d(if span.is_clamped {
                        colors.clamp_error
                    } else {
                        colors.lookahead_tick
                    }),
                    width: 1.5,
                    opacity: 0.95,
                });

                if !dense_mode && (x0 - pre_x) >= 22.0 {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(pre_x + 2.0, marker_y - 16.0, 44.0, 12.0),
                        format_lookahead_ms(span.lookahead_ms),
                        8.5,
                        ArticulationLaneColors::draw2d(line_color),
                    ));
                }
            }

            match span.kind {
                ArticulationKind::Direction => {
                    let bar_h = (plot_row.size.y - 18.0).clamp(20.0, 34.0);
                    let bar_y = plot_row.origin.y + (plot_row.size.y - bar_h) * 0.5;
                    let bar_w = (x1 - x0).max(26.0);
                    let bar_rect = Rect::new(x0, bar_y, bar_w, bar_h);

                    let stroke_color = if selected || hovered {
                        colors.focus_ring
                    } else if span.is_clamped {
                        colors.clamp_warning
                    } else {
                        swatch.border
                    };
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: bar_rect,
                        radii: [5.0; 4],
                        fill: swatch.fill_draw2d(),
                        stroke: ArticulationLaneColors::draw2d(stroke_color),
                        stroke_width: if selected { 2.0 } else { 1.0 },
                        opacity: 0.94,
                    });
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(
                            bar_rect.origin.x,
                            bar_rect.origin.y + 2.0,
                            4.0,
                            bar_h - 4.0,
                        ),
                        fill: swatch.accent_bar_draw2d(),
                        stroke: swatch.accent_bar_draw2d(),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });

                    if !dense_mode && bar_w >= 42.0 {
                        let caption = if span.is_clamped && bar_w >= 136.0 {
                            format!(
                                "{} · {} · {}",
                                span.label, span.keyswitch_label, COPY_CLAMP_WARNING_BADGE
                            )
                        } else if span.is_legato_overlap && bar_w >= 120.0 {
                            format!(
                                "{} · {} · {}",
                                span.label, span.keyswitch_label, COPY_LEGATO_OVERLAP_TAG
                            )
                        } else {
                            format!("{} · {}", span.label, span.keyswitch_label)
                        };
                        cmds.push(Draw2dCommand::text(
                            Rect::new(
                                bar_rect.origin.x + 8.0,
                                bar_rect.origin.y + (bar_h * 0.5 - 7.0).max(2.0),
                                (bar_w - 14.0).max(24.0),
                                14.0,
                            ),
                            caption,
                            10.0,
                            swatch.label_draw2d(),
                        ));
                    }

                    if span.is_legato_overlap && !dense_mode {
                        cmds.push(Draw2dCommand::Line {
                            start: Vec2::new(bar_rect.origin.x + 4.0, bar_rect.origin.y - 3.0),
                            end: Vec2::new(
                                bar_rect.origin.x + (bar_w * 0.45).min(64.0),
                                bar_rect.origin.y - 3.0,
                            ),
                            color: ArticulationLaneColors::draw2d(colors.legato_bridge),
                            width: 2.0,
                            opacity: 0.95,
                        });
                    }

                    if selected {
                        cmds.push(Draw2dCommand::Rect {
                            rect: Rect::new(
                                bar_rect.origin.x + bar_rect.size.x - 4.0,
                                bar_rect.origin.y + 4.0,
                                3.0,
                                (bar_h - 8.0).max(6.0),
                            ),
                            fill: ArticulationLaneColors::draw2d(colors.focus_ring),
                            stroke: ArticulationLaneColors::draw2d(colors.focus_ring),
                            stroke_width: 0.0,
                            opacity: 1.0,
                        });
                    }

                    if hovered || selected {
                        active_tooltip = Some((span, bar_rect));
                    }
                }
                ArticulationKind::Attribute => {
                    let cy = plot_row.origin.y + plot_row.size.y * 0.5;
                    let r = 7.0;
                    let diamond = vec![
                        Vec2::new(x0, cy - r),
                        Vec2::new(x0 + r, cy),
                        Vec2::new(x0, cy + r),
                        Vec2::new(x0 - r, cy),
                    ];
                    cmds.push(Draw2dCommand::FillPolygon {
                        points: diamond,
                        color: swatch.fill.to_rgba_array(),
                        opacity: 0.96,
                    });
                    cmds.push(Draw2dCommand::Circle {
                        center: Vec2::new(x0, cy),
                        radius: 2.5,
                        fill: swatch.label_draw2d(),
                        stroke: ArticulationLaneColors::draw2d(if selected {
                            colors.focus_ring
                        } else {
                            swatch.border
                        }),
                        stroke_width: 1.0,
                        opacity: 1.0,
                    });

                    let pill_rect = Rect::new(x0 + 10.0, cy - 10.0, 62.0, 20.0);
                    if !dense_mode
                        && pill_rect.origin.x + pill_rect.size.x
                            <= plot_row.origin.x + plot_row.size.x - 4.0
                    {
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: pill_rect,
                            radii: [10.0; 4],
                            fill: ArticulationLaneColors::draw2d(colors.card_bg),
                            stroke: ArticulationLaneColors::draw2d(if selected {
                                colors.focus_ring
                            } else {
                                swatch.border
                            }),
                            stroke_width: 1.0,
                            opacity: 0.95,
                        });
                        cmds.push(Draw2dCommand::text(
                            Rect::new(
                                pill_rect.origin.x + 8.0,
                                pill_rect.origin.y + 4.0,
                                48.0,
                                12.0,
                            ),
                            span.label.clone(),
                            9.5,
                            ArticulationLaneColors::draw2d(colors.text_primary),
                        ));
                    }

                    if hovered || selected {
                        active_tooltip = Some((span, pill_rect));
                    }
                }
            }
        }
    }

    push_playhead_cursor(
        plot,
        state.playhead_tick,
        state.visible_start_tick,
        state.visible_end_tick,
        colors,
        cmds,
    );

    if let Some((span, anchor)) = active_tooltip
        && cmds.len().saturating_sub(start_len) + 10 <= MAX_SWIMLANES_PRIMITIVES
    {
        push_span_tooltip(span, anchor, plot, colors, cmds);
    }

    let count = cmds.len().saturating_sub(start_len);
    if count > MAX_SWIMLANES_PRIMITIVES {
        cmds.truncate(start_len + MAX_SWIMLANES_PRIMITIVES);
        MAX_SWIMLANES_PRIMITIVES
    } else {
        count
    }
}

fn push_dynamic_curves_commands(
    state: &ArticulationLaneCanvasState,
    metrics: &ArticulationLaneLayoutMetrics,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let (Some(outer), Some(header), Some(plot)) = (
        metrics.dynamics_outer_rect,
        metrics.dynamics_header_rect,
        metrics.dynamics_plot_rect,
    ) else {
        return 0;
    };

    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: outer,
        radii: [8.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.panel_bg),
        stroke: ArticulationLaneColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: header,
        fill: ArticulationLaneColors::draw2d(colors.card_bg),
        stroke: ArticulationLaneColors::draw2d(colors.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            header.origin.x + 10.0,
            header.origin.y + 10.0,
            header.size.x - 20.0,
            16.0,
        ),
        COPY_DYNAMICS_HEADING,
        11.0,
        ArticulationLaneColors::draw2d(colors.text_primary),
    ));

    if let Some(cc1_rect) = metrics.cc1_toggle_rect {
        push_layer_toggle_pill(
            cc1_rect,
            COPY_CC1_LABEL,
            state.active_dynamic_layer == DynamicCurveLayer::Cc1Modulation,
            colors.cc1_line,
            colors,
            cmds,
        );
    }

    if let Some(cc11_rect) = metrics.cc11_toggle_rect {
        push_layer_toggle_pill(
            cc11_rect,
            COPY_CC11_LABEL,
            state.active_dynamic_layer == DynamicCurveLayer::Cc11Expression,
            colors.cc11_line,
            colors,
            cmds,
        );
    }

    let cc1_now = state.sample_curve_at_tick(DynamicCurveLayer::Cc1Modulation, state.playhead_tick);
    let cc11_now =
        state.sample_curve_at_tick(DynamicCurveLayer::Cc11Expression, state.playhead_tick);

    let readout_y = header.origin.y + 98.0;
    if readout_y + 34.0 <= header.origin.y + header.size.y {
        let active_name = match state.active_dynamic_layer {
            DynamicCurveLayer::Cc1Modulation => COPY_CC1_LABEL,
            DynamicCurveLayer::Cc11Expression => COPY_CC11_LABEL,
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                header.origin.x + 10.0,
                readout_y,
                (header.size.x - 16.0).max(60.0),
                14.0,
            ),
            format!("{COPY_ACTIVE_LAYER_PREFIX}{active_name}"),
            9.0,
            ArticulationLaneColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                header.origin.x + 10.0,
                readout_y + 18.0,
                (header.size.x - 16.0).max(60.0),
                14.0,
            ),
            format_dynamic_zone_readout(cc1_now, cc11_now),
            9.0,
            ArticulationLaneColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::Rect {
        rect: plot,
        fill: ArticulationLaneColors::draw2d(colors.canvas_bg),
        stroke: ArticulationLaneColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, &(low, high, mark)) in DYNAMIC_BANDS.iter().enumerate() {
        let y_top = ArticulationLaneLayoutMetrics::cc_value_to_y(plot, high);
        let y_bot = ArticulationLaneLayoutMetrics::cc_value_to_y(plot, low);
        let band_h = (y_bot - y_top).max(2.0);
        let band_color = if idx % 2 == 0 {
            colors.dynamic_band_even
        } else {
            colors.dynamic_band_odd
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                plot.origin.x + 1.0,
                y_top,
                (plot.size.x - 2.0).max(10.0),
                band_h,
            ),
            fill: ArticulationLaneColors::draw2d(band_color),
            stroke: ArticulationLaneColors::draw2d(colors.grid_subdivision),
            stroke_width: 0.5,
            opacity: 0.7,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x + 6.0,
                y_top + (band_h * 0.5 - 6.0).max(0.0),
                28.0,
                13.0,
            ),
            mark,
            9.5,
            ArticulationLaneColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x + 2.0,
            outer.origin.y + 2.0,
            34.0,
            11.0,
        ),
        COPY_DYNAMIC_RULER_TITLE,
        8.0,
        ArticulationLaneColors::draw2d(colors.text_disabled),
    ));

    push_bar_grid(
        plot,
        None,
        state.visible_start_tick,
        state.visible_end_tick,
        colors,
        cmds,
    );

    let cc1_screen = project_curve_points(
        &state.cc1_points,
        plot,
        state.visible_start_tick,
        state.visible_end_tick,
        36,
    );
    if cc1_screen.len() >= 2 {
        let mut fill_poly = Vec::with_capacity(cc1_screen.len() + 2);
        let bottom_y = plot.origin.y + plot.size.y;
        fill_poly.push(Vec2::new(cc1_screen[0].x, bottom_y));
        fill_poly.extend_from_slice(&cc1_screen);
        if let Some(last) = cc1_screen.last() {
            fill_poly.push(Vec2::new(last.x, bottom_y));
        }
        cmds.push(Draw2dCommand::FillPolygon {
            points: fill_poly,
            color: colors.cc1_fill.to_rgba_array(),
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: cc1_screen.clone(),
            color: ArticulationLaneColors::draw2d(colors.cc1_line),
            width: 2.2,
            closed: false,
            opacity: 1.0,
        });
    }

    let cc11_screen = project_curve_points(
        &state.cc11_points,
        plot,
        state.visible_start_tick,
        state.visible_end_tick,
        32,
    );
    if cc11_screen.len() >= 2 {
        for seg in cc11_screen.windows(2) {
            push_dashed_segment(seg[0], seg[1], colors.cc11_line, 3, cmds);
        }
    }

    for (idx, pt) in cc1_screen.iter().copied().enumerate() {
        if cmds.len().saturating_sub(start_len) + 4 >= MAX_DYNAMIC_CURVE_PRIMITIVES {
            break;
        }
        let is_selected =
            state.selected_dynamic_node == Some((DynamicCurveLayer::Cc1Modulation, idx));
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: if is_selected { 5.2 } else { 3.8 },
            fill: ArticulationLaneColors::draw2d(colors.cc1_node),
            stroke: ArticulationLaneColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                colors.cc1_line
            }),
            stroke_width: if is_selected { 2.0 } else { 1.2 },
            opacity: 1.0,
        });
    }

    for (idx, pt) in cc11_screen.iter().copied().enumerate() {
        if cmds.len().saturating_sub(start_len) + 4 >= MAX_DYNAMIC_CURVE_PRIMITIVES {
            break;
        }
        let is_selected =
            state.selected_dynamic_node == Some((DynamicCurveLayer::Cc11Expression, idx));
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: if is_selected { 4.8 } else { 3.4 },
            fill: ArticulationLaneColors::draw2d(colors.canvas_bg),
            stroke: ArticulationLaneColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                colors.cc11_line
            }),
            stroke_width: if is_selected { 2.0 } else { 1.6 },
            opacity: 1.0,
        });
    }

    push_playhead_cursor(
        plot,
        state.playhead_tick,
        state.visible_start_tick,
        state.visible_end_tick,
        colors,
        cmds,
    );

    let count = cmds.len().saturating_sub(start_len);
    if count > MAX_DYNAMIC_CURVE_PRIMITIVES {
        cmds.truncate(start_len + MAX_DYNAMIC_CURVE_PRIMITIVES);
        MAX_DYNAMIC_CURVE_PRIMITIVES
    } else {
        count
    }
}

fn push_bar_grid(
    plot: Rect,
    ruler_rect: Option<Rect>,
    visible_start_tick: u64,
    visible_end_tick: u64,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let total_ticks = visible_end_tick.saturating_sub(visible_start_tick).max(1);
    let bars = ((total_ticks / DEFAULT_TICKS_PER_BAR) as usize).clamp(1, 16);
    for bar in 0..=bars {
        let tick = visible_start_tick.saturating_add((bar as u64) * DEFAULT_TICKS_PER_BAR);
        if tick > visible_end_tick {
            break;
        }
        let x = ArticulationLaneLayoutMetrics::tick_to_x(
            plot,
            tick,
            visible_start_tick,
            visible_end_tick,
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: ArticulationLaneColors::draw2d(colors.grid_bar),
            width: 1.0,
            opacity: 0.75,
        });
        if let Some(ruler) = ruler_rect
            && bar < bars
        {
            cmds.push(Draw2dCommand::text(
                Rect::new(x + 6.0, ruler.origin.y + 5.0, 64.0, 14.0),
                format_bar_label((bar as u32) + 1),
                9.5,
                ArticulationLaneColors::draw2d(colors.text_secondary),
            ));
        }
    }
}

fn push_playhead_cursor(
    plot: Rect,
    playhead_tick: u64,
    visible_start_tick: u64,
    visible_end_tick: u64,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if playhead_tick < visible_start_tick || playhead_tick > visible_end_tick {
        return;
    }
    let x = ArticulationLaneLayoutMetrics::tick_to_x(
        plot,
        playhead_tick,
        visible_start_tick,
        visible_end_tick,
    );
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x, plot.origin.y),
        end: Vec2::new(x, plot.origin.y + plot.size.y),
        color: ArticulationLaneColors::draw2d(colors.playhead),
        width: 1.8,
        opacity: 0.95,
    });
}

fn push_span_tooltip(
    span: &ArticulationSpanVm,
    anchor: Rect,
    plot: Rect,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let tip_w = 224.0;
    let tip_h = if span.is_clamped { 84.0 } else { 68.0 };
    let max_x = (plot.origin.x + plot.size.x - tip_w - 8.0).max(plot.origin.x + 8.0);
    let tip_x = (anchor.origin.x + 12.0).clamp(plot.origin.x + 8.0, max_x);
    let max_y = (plot.origin.y + plot.size.y - tip_h - 6.0).max(plot.origin.y + 6.0);
    let tip_y = (anchor.origin.y + anchor.size.y + 6.0).clamp(plot.origin.y + 6.0, max_y);
    let tip_rect = Rect::new(tip_x, tip_y, tip_w, tip_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: tip_rect,
        radii: [6.0; 4],
        fill: ArticulationLaneColors::draw2d(colors.overlay_bg),
        stroke: ArticulationLaneColors::draw2d(if span.is_clamped {
            colors.clamp_warning
        } else {
            colors.border_strong
        }),
        stroke_width: 1.2,
        opacity: 0.98,
    });

    let mode_text = match span.kind {
        ArticulationKind::Direction => COPY_ARTICULATION_DIRECTION,
        ArticulationKind::Attribute => COPY_ARTICULATION_ATTRIBUTE,
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tip_rect.origin.x + 10.0,
            tip_rect.origin.y + 7.0,
            tip_w - 20.0,
            15.0,
        ),
        format!("{COPY_TOOLTIP_TITLE} · {}（{mode_text}）", span.label),
        10.0,
        ArticulationLaneColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tip_rect.origin.x + 10.0,
            tip_rect.origin.y + 25.0,
            tip_w - 20.0,
            14.0,
        ),
        format!(
            "{COPY_TOOLTIP_TRIGGER}：{}",
            format_trigger_summary(&span.keyswitch_label, span.channel_one_based)
        ),
        9.5,
        ArticulationLaneColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tip_rect.origin.x + 10.0,
            tip_rect.origin.y + 42.0,
            tip_w - 20.0,
            14.0,
        ),
        format!(
            "{COPY_TOOLTIP_LOOKAHEAD}：{}",
            format_lookahead_ms(span.lookahead_ms)
        ),
        9.5,
        ArticulationLaneColors::draw2d(colors.text_secondary),
    ));
    if span.is_clamped {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tip_rect.origin.x + 10.0,
                tip_rect.origin.y + 60.0,
                tip_w - 20.0,
                14.0,
            ),
            COPY_TOOLTIP_CLAMP_ALERT,
            9.0,
            ArticulationLaneColors::draw2d(colors.clamp_warning),
        ));
    }
}

fn push_pill(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.focus_ring
    } else {
        colors.border_strong
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ArticulationLaneColors::draw2d(fill),
        stroke: ArticulationLaneColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 7.0,
            rect.origin.y + 6.0,
            (rect.size.x - 14.0).max(20.0),
            16.0,
        ),
        label,
        10.0,
        ArticulationLaneColors::draw2d(text_color),
    ));
}

fn push_status_badge(
    rect: Rect,
    label: &str,
    fill: crate::views::studio_theme::palette::Rgba8,
    stroke: crate::views::studio_theme::palette::Rgba8,
    text_color: crate::views::studio_theme::palette::Rgba8,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ArticulationLaneColors::draw2d(fill),
        stroke: ArticulationLaneColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 6.0,
            (rect.size.x - 12.0).max(20.0),
            16.0,
        ),
        label,
        9.5,
        ArticulationLaneColors::draw2d(text_color),
    ));
}

fn push_layer_toggle_pill(
    rect: Rect,
    label: &str,
    active: bool,
    swatch_color: crate::views::studio_theme::palette::Rgba8,
    colors: &ArticulationLaneColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ArticulationLaneColors::draw2d(if active {
            colors.selection_fill
        } else {
            colors.panel_bg
        }),
        stroke: ArticulationLaneColors::draw2d(if active {
            colors.selection_border
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 11.0, rect.origin.y + rect.size.y * 0.5),
        radius: 4.0,
        fill: ArticulationLaneColors::draw2d(swatch_color),
        stroke: ArticulationLaneColors::draw2d(swatch_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 20.0,
            rect.origin.y + 5.0,
            (rect.size.x - 24.0).max(40.0),
            14.0,
        ),
        label,
        9.5,
        ArticulationLaneColors::draw2d(colors.text_primary),
    ));
}

fn push_dashed_horizontal_line(
    x_start: f32,
    x_end: f32,
    y: f32,
    color: crate::views::studio_theme::palette::Rgba8,
    max_dashes: usize,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let span = x_end - x_start;
    if span <= 2.0 {
        return;
    }
    let dashes = max_dashes.max(1);
    let step = span / (dashes as f32);
    for idx in 0..dashes {
        let sx = x_start + (idx as f32) * step;
        let ex = (sx + step * 0.62).min(x_end);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sx, y),
            end: Vec2::new(ex, y),
            color: ArticulationLaneColors::draw2d(color),
            width: 1.5,
            opacity: 0.9,
        });
    }
}

fn push_dashed_segment(
    a: Vec2,
    b: Vec2,
    color: crate::views::studio_theme::palette::Rgba8,
    dash_count: usize,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let count = dash_count.max(1);
    for idx in 0..count {
        let t0 = (idx as f32) / (count as f32);
        let t1 = ((idx as f32) + 0.65) / (count as f32);
        let p0 = Vec2::new(a.x + (b.x - a.x) * t0, a.y + (b.y - a.y) * t0);
        let p1 = Vec2::new(a.x + (b.x - a.x) * t1, a.y + (b.y - a.y) * t1);
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: ArticulationLaneColors::draw2d(color),
            width: 1.8,
            opacity: 0.92,
        });
    }
}

#[must_use]
fn project_curve_points(
    points: &[DynamicCurvePointVm],
    plot: Rect,
    visible_start_tick: u64,
    visible_end_tick: u64,
    max_points: usize,
) -> Vec<Vec2> {
    if points.is_empty() {
        return Vec::new();
    }
    let stride = if points.len() > max_points {
        (points.len() / max_points).max(1)
    } else {
        1
    };
    let mut projected = Vec::with_capacity(points.len().min(max_points + 2));
    for (idx, pt) in points.iter().enumerate() {
        if idx % stride == 0 || idx + 1 == points.len() {
            let x = ArticulationLaneLayoutMetrics::tick_to_x(
                plot,
                pt.tick,
                visible_start_tick,
                visible_end_tick,
            );
            let y = ArticulationLaneLayoutMetrics::cc_value_to_y(plot, pt.value);
            projected.push(Vec2::new(x, y));
        }
    }
    projected
}

#[must_use]
fn hit_test_span(
    metrics: &ArticulationLaneLayoutMetrics,
    state: &ArticulationLaneCanvasState,
    px: f32,
    py: f32,
) -> Option<(u32, Option<bool>)> {
    for &(group_id, _, plot_row) in &metrics.group_row_rects {
        if !rect_contains(plot_row, px, py) {
            continue;
        }
        let collapsed = state
            .groups
            .iter()
            .find(|g| g.group_id == group_id)
            .is_some_and(|g| g.collapsed);
        if collapsed {
            continue;
        }
        for span in state.spans.iter().filter(|s| s.group_id == group_id) {
            let x0 = ArticulationLaneLayoutMetrics::tick_to_x(
                plot_row,
                span.start_tick,
                state.visible_start_tick,
                state.visible_end_tick,
            );
            let x1 = ArticulationLaneLayoutMetrics::tick_to_x(
                plot_row,
                span.end_tick,
                state.visible_start_tick,
                state.visible_end_tick,
            );
            match span.kind {
                ArticulationKind::Direction => {
                    let bar_w = (x1 - x0).max(26.0);
                    let bar_rect =
                        Rect::new(x0, plot_row.origin.y + 4.0, bar_w, plot_row.size.y - 8.0);
                    if rect_contains(bar_rect, px, py) {
                        if (px - (bar_rect.origin.x + bar_rect.size.x)).abs()
                            <= EDGE_HIT_HALF_WIDTH_PX
                        {
                            return Some((span.id, Some(true)));
                        }
                        if (px - bar_rect.origin.x).abs() <= EDGE_HIT_HALF_WIDTH_PX {
                            return Some((span.id, Some(false)));
                        }
                        return Some((span.id, None));
                    }
                }
                ArticulationKind::Attribute => {
                    if (px - x0).abs() <= 14.0 {
                        return Some((span.id, None));
                    }
                }
            }
        }
    }
    None
}

#[must_use]
fn hit_test_dynamic_node(
    plot: Rect,
    state: &ArticulationLaneCanvasState,
    px: f32,
    py: f32,
) -> Option<(DynamicCurveLayer, usize)> {
    let max_d2 = NODE_HIT_RADIUS_PX * NODE_HIT_RADIUS_PX;
    let mut best: Option<(DynamicCurveLayer, usize, f32)> = None;

    for (layer, points) in [
        (DynamicCurveLayer::Cc1Modulation, &state.cc1_points),
        (DynamicCurveLayer::Cc11Expression, &state.cc11_points),
    ] {
        for (idx, pt) in points.iter().enumerate() {
            let x = ArticulationLaneLayoutMetrics::tick_to_x(
                plot,
                pt.tick,
                state.visible_start_tick,
                state.visible_end_tick,
            );
            let y = ArticulationLaneLayoutMetrics::cc_value_to_y(plot, pt.value);
            let dx = px - x;
            let dy = py - y;
            let d2 = dx * dx + dy * dy;
            if d2 <= max_d2 && best.is_none_or(|(_, _, bd)| d2 < bd) {
                best = Some((layer, idx, d2));
            }
        }
    }

    best.map(|(layer, idx, _)| (layer, idx))
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
