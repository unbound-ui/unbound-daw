use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::adaptive_music_graph_ui::copy::{
    COPY_BRIDGE_BADGE, COPY_EMPTY_GRAPH_HINT, COPY_GRAPH_HEADING, COPY_STATUS_ACTIVE,
    COPY_STATUS_PENDING, COPY_STATUS_WARNING,
};
use crate::views::adaptive_music_graph_ui::state::{
    ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES, AdaptiveMusicGraphLayout, AdaptiveMusicGraphUiState,
    SegmentNodeVm, TransitionEdgeVm,
};
use crate::views::adaptive_music_graph_ui::theme_bridge::AdaptiveGraphColors;

const MAX_RENDERED_NODES: usize = 12;
const MAX_RENDERED_EDGES: usize = 18;
const BEZIER_SAMPLES: usize = 16;
const RING_SAMPLES: usize = 16;

pub fn push_graph_canvas_commands(
    state: &AdaptiveMusicGraphUiState,
    layout: &AdaptiveMusicGraphLayout,
    colors: &AdaptiveGraphColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.graph_panel_rect;
    let plot = layout.graph_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.panel_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 220.0, 18.0),
        COPY_GRAPH_HEADING,
        12.5,
        AdaptiveGraphColors::draw2d(colors.text_primary),
    ));

    let legend_x = panel.origin.x + panel.size.x - 246.0;
    push_legend_chip(
        cmds,
        legend_x,
        panel.origin.y + 10.0,
        colors.accent_primary,
        COPY_STATUS_ACTIVE,
        colors,
    );
    push_legend_chip(
        cmds,
        legend_x + 68.0,
        panel.origin.y + 10.0,
        colors.status_warning,
        COPY_STATUS_PENDING,
        colors,
    );
    push_legend_chip(
        cmds,
        legend_x + 136.0,
        panel.origin.y + 10.0,
        colors.bridge_accent,
        COPY_BRIDGE_BADGE,
        colors,
    );
    push_legend_chip(
        cmds,
        legend_x + 194.0,
        panel.origin.y + 10.0,
        colors.status_error,
        COPY_STATUS_WARNING,
        colors,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.plot_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_plot_grid(cmds, plot, colors);

    let visible_nodes: Vec<&SegmentNodeVm> = state.nodes.iter().take(MAX_RENDERED_NODES).collect();
    if visible_nodes.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + 16.0,
                plot.origin.y + plot.size.y * 0.5 - 10.0,
                (plot.size.x - 32.0).max(80.0),
                20.0,
            ),
            COPY_EMPTY_GRAPH_HINT,
            13.0,
            AdaptiveGraphColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start_len;
    }

    let mut node_rects: BTreeMap<u32, Rect> = BTreeMap::new();
    for node in &visible_nodes {
        node_rects.insert(node.segment_id, layout.node_rect(node.pos_norm));
    }

    let mut pair_counts: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for edge in state.edges.iter().take(MAX_RENDERED_EDGES) {
        let key = if edge.from_segment_id <= edge.to_segment_id {
            (edge.from_segment_id, edge.to_segment_id)
        } else {
            (edge.to_segment_id, edge.from_segment_id)
        };
        let entry = pair_counts.entry(key).or_insert(0);
        *entry += 1;
    }

    let mut pair_seen: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for edge in state.edges.iter().take(MAX_RENDERED_EDGES) {
        if cmds.len() - start_len + 10 > ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES {
            break;
        }
        let Some(&from_rect) = node_rects.get(&edge.from_segment_id) else {
            continue;
        };
        let Some(&to_rect) = node_rects.get(&edge.to_segment_id) else {
            continue;
        };
        let key = if edge.from_segment_id <= edge.to_segment_id {
            (edge.from_segment_id, edge.to_segment_id)
        } else {
            (edge.to_segment_id, edge.from_segment_id)
        };
        let total_pair = pair_counts.get(&key).copied().unwrap_or(1);
        let idx_pair = pair_seen.entry(key).or_insert(0);
        let current_idx = *idx_pair;
        *idx_pair += 1;

        let curve_bias = if total_pair > 1 {
            let dir = if edge.from_segment_id <= edge.to_segment_id {
                1.0
            } else {
                -1.0
            };
            let spread = (current_idx as f32 - (total_pair as f32 - 1.0) * 0.5).abs() + 1.0;
            dir * spread * 22.0
        } else {
            0.0
        };

        let is_selected = state.selected_rule_id == Some(edge.rule_id);
        push_transition_edge(
            cmds,
            edge,
            from_rect,
            to_rect,
            curve_bias,
            is_selected,
            colors,
        );
    }

    for (idx, node) in visible_nodes.iter().enumerate() {
        if cmds.len() - start_len + 16 > ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES {
            break;
        }
        let Some(&rect) = node_rects.get(&node.segment_id) else {
            continue;
        };
        push_segment_node(cmds, idx, node, rect, colors);
    }

    cmds.len() - start_len
}

fn push_legend_chip(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    dot_color: crate::views::studio_theme::palette::Rgba8,
    label: &str,
    colors: &AdaptiveGraphColors,
) {
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 4.0, y + 6.0),
        radius: 3.5,
        fill: AdaptiveGraphColors::draw2d(dot_color),
        stroke: AdaptiveGraphColors::draw2d(dot_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 11.0, y - 1.0, 54.0, 15.0),
        label,
        10.5,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));
}

fn push_plot_grid(cmds: &mut Vec<Draw2dCommand>, plot: Rect, colors: &AdaptiveGraphColors) {
    let v_cols = 8usize;
    for i in 1..v_cols {
        let t = i as f32 / v_cols as f32;
        let x = plot.origin.x + t * plot.size.x;
        let line_color = if i % 2 == 0 {
            colors.grid_major
        } else {
            colors.grid_minor
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: AdaptiveGraphColors::draw2d(line_color),
            width: 1.0,
            opacity: 0.35,
        });
    }
    let h_rows = 4usize;
    for j in 1..h_rows {
        let t = j as f32 / h_rows as f32;
        let y = plot.origin.y + t * plot.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: AdaptiveGraphColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.3,
        });
    }
}

fn anchor_point(rect: Rect, target: Vec2) -> Vec2 {
    let cx = rect.origin.x + rect.size.x * 0.5;
    let cy = rect.origin.y + rect.size.y * 0.5;
    let dx = target.x - cx;
    let dy = target.y - cy;
    if dx.abs() < 0.001 && dy.abs() < 0.001 {
        return Vec2::new(cx, cy);
    }
    let hw = rect.size.x * 0.5;
    let hh = rect.size.y * 0.5;
    let sx = if dx.abs() > 0.001 {
        hw / dx.abs()
    } else {
        f32::MAX
    };
    let sy = if dy.abs() > 0.001 {
        hh / dy.abs()
    } else {
        f32::MAX
    };
    let s = sx.min(sy);
    Vec2::new(cx + dx * s, cy + dy * s)
}

fn cubic_bezier(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let u = 1.0 - t;
    let uu = u * u;
    let uuu = uu * u;
    let tt = t * t;
    let ttt = tt * t;
    Vec2::new(
        uuu * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + ttt * p3.x,
        uuu * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + ttt * p3.y,
    )
}

fn push_transition_edge(
    cmds: &mut Vec<Draw2dCommand>,
    edge: &TransitionEdgeVm,
    from_rect: Rect,
    to_rect: Rect,
    curve_bias: f32,
    is_selected: bool,
    colors: &AdaptiveGraphColors,
) {
    let c0 = Vec2::new(
        from_rect.origin.x + from_rect.size.x * 0.5,
        from_rect.origin.y + from_rect.size.y * 0.5,
    );
    let c1 = Vec2::new(
        to_rect.origin.x + to_rect.size.x * 0.5,
        to_rect.origin.y + to_rect.size.y * 0.5,
    );
    let p0 = anchor_point(from_rect, c1);
    let p3 = anchor_point(to_rect, c0);
    let dx = p3.x - p0.x;
    let dy = p3.y - p0.y;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / dist;
    let ny = dx / dist;
    let pull = (dist * 0.28).clamp(24.0, 90.0);

    let ctrl1 = Vec2::new(
        p0.x + (dx / dist) * pull + nx * curve_bias,
        p0.y + (dy / dist) * pull + ny * curve_bias,
    );
    let ctrl2 = Vec2::new(
        p3.x - (dx / dist) * pull + nx * curve_bias,
        p3.y - (dy / dist) * pull + ny * curve_bias,
    );

    let mut points = Vec::with_capacity(BEZIER_SAMPLES + 1);
    for i in 0..=BEZIER_SAMPLES {
        let t = i as f32 / BEZIER_SAMPLES as f32;
        points.push(cubic_bezier(p0, ctrl1, ctrl2, p3, t));
    }

    let stroke_color = if edge.is_active_transition {
        colors.accent_primary
    } else if edge.has_bridge_segment {
        colors.bridge_accent
    } else if is_selected {
        colors.focus_ring
    } else {
        colors.border_strong
    };

    if edge.is_active_transition || is_selected {
        cmds.push(Draw2dCommand::Polyline {
            points: points.clone(),
            color: AdaptiveGraphColors::draw2d(stroke_color),
            width: 5.0,
            closed: false,
            opacity: 0.22,
        });
    }

    let width = if edge.is_active_transition {
        2.6
    } else if is_selected {
        2.2
    } else {
        1.5
    };
    cmds.push(Draw2dCommand::Polyline {
        points: points.clone(),
        color: AdaptiveGraphColors::draw2d(stroke_color),
        width,
        closed: false,
        opacity: if edge.is_active_transition || is_selected {
            1.0
        } else {
            0.85
        },
    });

    if let (Some(&prev), Some(&tip)) = (points.get(BEZIER_SAMPLES - 1), points.get(BEZIER_SAMPLES))
    {
        let adx = tip.x - prev.x;
        let ady = tip.y - prev.y;
        let alen = (adx * adx + ady * ady).sqrt().max(0.001);
        let ux = adx / alen;
        let uy = ady / alen;
        let wing_l = Vec2::new(tip.x - ux * 9.0 - uy * 4.5, tip.y - uy * 9.0 + ux * 4.5);
        let wing_r = Vec2::new(tip.x - ux * 9.0 + uy * 4.5, tip.y - uy * 9.0 - ux * 4.5);
        cmds.push(Draw2dCommand::FillPolygon {
            points: vec![tip, wing_l, wing_r],
            color: stroke_color.to_rgba_array(),
            opacity: 1.0,
        });
    }

    let mid = cubic_bezier(p0, ctrl1, ctrl2, p3, 0.5);
    let label_chars = edge.sync_label_zh.chars().count().max(2) as f32;
    let badge_w =
        (label_chars * 10.5 + if edge.has_bridge_segment { 22.0 } else { 14.0 }).clamp(48.0, 96.0);
    let badge_h = 17.0;
    let badge_rect = Rect::new(
        mid.x - badge_w * 0.5,
        mid.y - badge_h * 0.5,
        badge_w,
        badge_h,
    );
    let badge_fill = if edge.is_active_transition {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [8.0; 4],
        fill: AdaptiveGraphColors::draw2d(badge_fill),
        stroke: AdaptiveGraphColors::draw2d(stroke_color),
        stroke_width: 1.0,
        opacity: 0.96,
    });

    let text_offset_x = if edge.has_bridge_segment {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                badge_rect.origin.x + 8.0,
                badge_rect.origin.y + badge_h * 0.5,
            ),
            radius: 3.0,
            fill: AdaptiveGraphColors::draw2d(colors.bridge_accent),
            stroke: AdaptiveGraphColors::draw2d(colors.bridge_accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        14.0
    } else {
        6.0
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + text_offset_x,
            badge_rect.origin.y + 1.5,
            (badge_rect.size.x - text_offset_x - 4.0).max(20.0),
            14.0,
        ),
        edge.sync_label_zh.as_str(),
        9.5,
        AdaptiveGraphColors::draw2d(if edge.is_active_transition {
            colors.text_primary
        } else {
            colors.text_secondary
        }),
    ));
}

fn push_segment_node(
    cmds: &mut Vec<Draw2dCommand>,
    idx: usize,
    node: &SegmentNodeVm,
    rect: Rect,
    colors: &AdaptiveGraphColors,
) {
    let shadow_rect = Rect::new(
        rect.origin.x + 2.0,
        rect.origin.y + 3.0,
        rect.size.x,
        rect.size.y,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: shadow_rect,
        radii: [8.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.card_shadow()),
        stroke: AdaptiveGraphColors::draw2d(colors.card_shadow()),
        stroke_width: 0.0,
        opacity: 0.45,
    });

    let border_color = if node.is_active {
        colors.accent_primary
    } else if node.has_diagnostic_warning {
        colors.status_error
    } else if node.is_pending_dest {
        colors.status_warning
    } else if node.is_selected {
        colors.focus_ring
    } else {
        colors.border_strong
    };

    let fill_color = if node.is_active {
        colors.soft_tint(colors.card_bg, colors.accent_primary, 0.14)
    } else if node.has_diagnostic_warning {
        colors.soft_tint(colors.card_bg, colors.status_error, 0.08)
    } else {
        colors.card_bg
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AdaptiveGraphColors::draw2d(fill_color),
        stroke: AdaptiveGraphColors::draw2d(border_color),
        stroke_width: if node.is_active || node.is_selected {
            2.0
        } else {
            1.2
        },
        opacity: 1.0,
    });

    let accent = colors.track_accent(idx);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            rect.origin.x + 1.0,
            rect.origin.y + 1.0,
            rect.size.x - 2.0,
            5.0,
        ),
        radii: [7.0, 7.0, 0.0, 0.0],
        fill: AdaptiveGraphColors::draw2d(accent),
        stroke: AdaptiveGraphColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let text_w = (rect.size.x - 52.0).max(60.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 12.0, text_w, 18.0),
        node.name_zh.as_str(),
        12.5,
        AdaptiveGraphColors::draw2d(colors.text_primary),
    ));

    let bpm_pill_rect = Rect::new(
        rect.origin.x + 10.0,
        rect.origin.y + 34.0,
        (rect.size.x - 62.0).clamp(68.0, 102.0),
        17.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bpm_pill_rect,
        radii: [4.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.panel_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bpm_pill_rect.origin.x + 4.0,
            bpm_pill_rect.origin.y + 1.5,
            bpm_pill_rect.size.x - 8.0,
            14.0,
        ),
        node.bpm_label.as_str(),
        9.5,
        AdaptiveGraphColors::draw2d(colors.text_secondary),
    ));

    if node.is_active {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + rect.size.y - 17.0,
                60.0,
                13.0,
            ),
            COPY_STATUS_ACTIVE,
            9.5,
            AdaptiveGraphColors::draw2d(colors.accent_primary),
        ));
    } else if node.is_pending_dest {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + rect.size.y - 17.0,
                60.0,
                13.0,
            ),
            COPY_STATUS_PENDING,
            9.5,
            AdaptiveGraphColors::draw2d(colors.status_warning),
        ));
    }

    let ring_center = Vec2::new(
        rect.origin.x + rect.size.x - 24.0,
        rect.origin.y + rect.size.y * 0.56,
    );
    let ring_radius = 14.0;
    cmds.push(Draw2dCommand::Circle {
        center: ring_center,
        radius: ring_radius,
        fill: AdaptiveGraphColors::draw2d(colors.plot_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 2.5,
        opacity: 1.0,
    });

    let progress = if node.play_progress_norm.is_finite() {
        node.play_progress_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if progress > 0.01 {
        let mut arc_pts = Vec::with_capacity(RING_SAMPLES + 1);
        let steps = ((RING_SAMPLES as f32) * progress).ceil().max(2.0) as usize;
        for i in 0..=steps {
            let frac = (i as f32 / steps as f32) * progress;
            let angle = -PI * 0.5 + frac * TAU;
            arc_pts.push(Vec2::new(
                ring_center.x + angle.cos() * ring_radius,
                ring_center.y + angle.sin() * ring_radius,
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: arc_pts,
            color: AdaptiveGraphColors::draw2d(colors.accent_primary),
            width: 2.8,
            closed: false,
            opacity: 1.0,
        });
    }

    let pct_text = if node.is_active {
        format!("{:.0}%", progress * 100.0)
    } else {
        format!("{}", node.segment_id)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(ring_center.x - 12.0, ring_center.y - 6.0, 24.0, 12.0),
        pct_text,
        8.5,
        AdaptiveGraphColors::draw2d(if node.is_active {
            colors.text_primary
        } else {
            colors.text_secondary
        }),
    ));

    if node.has_diagnostic_warning {
        let warn_rect = Rect::new(
            rect.origin.x + rect.size.x - 40.0,
            rect.origin.y + 10.0,
            32.0,
            15.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: warn_rect,
            radii: [7.0; 4],
            fill: AdaptiveGraphColors::draw2d(colors.status_error),
            stroke: AdaptiveGraphColors::draw2d(colors.status_error),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                warn_rect.origin.x + 2.0,
                warn_rect.origin.y + 1.0,
                28.0,
                13.0,
            ),
            COPY_STATUS_WARNING,
            9.0,
            AdaptiveGraphColors::draw2d(colors.text_on_accent),
        ));
    }
}
