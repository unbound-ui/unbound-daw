use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_response_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_FREQ_TICKS, COPY_RESPONSE_LEGEND_MOD, COPY_RESPONSE_LEGEND_TOTAL,
    COPY_RESPONSE_TITLE, format_node_readout_zh, node_badge_zh, node_name_zh,
};
use crate::views::analog_filter_response_canvas_ui::state::{
    ANAFILT_CANVAS_NODE_COUNT, ANAFILT_CANVAS_RESPONSE_BINS, ANAFILT_MAX_DB, ANAFILT_MAX_RESONANCE,
    ANAFILT_MIN_DB, ANAFILT_MIN_RESONANCE, AnalogFilterCanvasAction, AnalogFilterCanvasViewState,
    freq_hz_to_norm, norm_to_freq_hz,
};
use crate::views::analog_filter_response_canvas_ui::theme_bridge::AnalogFilterCanvasColors;

pub const RESPONSE_MAX_PRIMITIVES: usize = 700;

const FREQ_GRID_HZ: [f32; 9] = [
    20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 20_000.0,
];

const DB_GRID_VALUES: [f32; 5] = [24.0, 12.0, 0.0, -12.0, -24.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResponsePanelLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub node_pill_y: f32,
    pub node_pill_h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponsePanelStats {
    pub total_primitives: usize,
    pub response_segments: usize,
    pub rendered_nodes: usize,
}

impl ResponsePanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let left_margin = 58.0_f32;
        let right_margin = 16.0_f32;
        let top_margin = 36.0_f32;
        let bottom_margin = 24.0_f32;
        let plot_w = (panel_rect.size.x - left_margin - right_margin).max(160.0);
        let plot_h = (panel_rect.size.y - top_margin - bottom_margin).max(96.0);
        let plot_rect = Rect::new(
            panel_rect.origin.x + left_margin,
            panel_rect.origin.y + top_margin,
            plot_w,
            plot_h,
        );
        Self {
            panel_rect,
            plot_rect,
            node_pill_y: panel_rect.origin.y + 8.0,
            node_pill_h: 20.0,
        }
    }

    #[must_use]
    pub fn node_pill_rect(&self, node_index: usize) -> Rect {
        let idx = node_index.min(ANAFILT_CANVAS_NODE_COUNT - 1);
        let pill_w = 62.0_f32;
        let gap = 6.0_f32;
        let start_x = self.panel_rect.origin.x + 178.0;
        Rect::new(
            start_x + (idx as f32) * (pill_w + gap),
            self.node_pill_y,
            pill_w,
            self.node_pill_h,
        )
    }

    #[must_use]
    pub fn freq_to_x(&self, hz: f32) -> f32 {
        self.plot_rect.origin.x + freq_hz_to_norm(hz) * self.plot_rect.size.x
    }

    #[must_use]
    pub fn x_to_freq(&self, x: f32) -> f32 {
        let norm = ((x - self.plot_rect.origin.x) / self.plot_rect.size.x.max(1.0)).clamp(0.0, 1.0);
        norm_to_freq_hz(norm)
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(ANAFILT_MIN_DB, ANAFILT_MAX_DB)
        } else {
            0.0
        };
        let norm = (clamped - ANAFILT_MIN_DB) / (ANAFILT_MAX_DB - ANAFILT_MIN_DB);
        self.plot_rect.origin.y + self.plot_rect.size.y * (1.0 - norm)
    }

    #[must_use]
    pub fn resonance_to_y(&self, resonance: f32) -> f32 {
        let clamped = if resonance.is_finite() {
            resonance.clamp(ANAFILT_MIN_RESONANCE, ANAFILT_MAX_RESONANCE)
        } else {
            0.0
        };
        let norm = clamped / ANAFILT_MAX_RESONANCE;
        let pad_y = 14.0_f32;
        let usable_h = (self.plot_rect.size.y - pad_y * 2.0).max(20.0);
        self.plot_rect.origin.y + pad_y + usable_h * (1.0 - norm)
    }

    #[must_use]
    pub fn y_to_resonance(&self, y: f32) -> f32 {
        let pad_y = 14.0_f32;
        let usable_h = (self.plot_rect.size.y - pad_y * 2.0).max(20.0);
        let top = self.plot_rect.origin.y + pad_y;
        let norm = (1.0 - (y - top) / usable_h).clamp(0.0, 1.0);
        (norm * ANAFILT_MAX_RESONANCE).clamp(ANAFILT_MIN_RESONANCE, ANAFILT_MAX_RESONANCE)
    }

    #[must_use]
    pub fn node_handle_center(&self, cutoff_hz: f32, resonance: f32) -> Vec2 {
        Vec2::new(self.freq_to_x(cutoff_hz), self.resonance_to_y(resonance))
    }
}

fn point_in_rect(x: f32, y: f32, rect: Rect) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_response_panel(
    state: &AnalogFilterCanvasViewState,
    layout: &ResponsePanelLayout,
    x: f32,
    y: f32,
) -> Option<AnalogFilterCanvasAction> {
    for idx in 0..ANAFILT_CANVAS_NODE_COUNT {
        if point_in_rect(x, y, layout.node_pill_rect(idx)) {
            return Some(AnalogFilterCanvasAction::SelectNode(idx as u8));
        }
    }

    let selected = state.clamped_selected_node();
    let hit_radius_sq = 16.0_f32 * 16.0_f32;
    for (idx, raw_node) in state.nodes.iter().enumerate() {
        let node = raw_node.sanitized();
        let center = layout.node_handle_center(node.cutoff_hz, node.resonance);
        let dx = x - center.x;
        let dy = y - center.y;
        if dx * dx + dy * dy <= hit_radius_sq {
            if idx == selected {
                return Some(AnalogFilterCanvasAction::DragNodeCutoffResonance {
                    node_index: idx as u8,
                    cutoff_hz: layout.x_to_freq(x),
                    resonance: layout.y_to_resonance(y),
                });
            }
            return Some(AnalogFilterCanvasAction::SelectNode(idx as u8));
        }
    }

    if point_in_rect(x, y, layout.plot_rect) {
        return Some(AnalogFilterCanvasAction::DragNodeCutoffResonance {
            node_index: selected as u8,
            cutoff_hz: layout.x_to_freq(x),
            resonance: layout.y_to_resonance(y),
        });
    }

    None
}

pub fn push_response_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AnalogFilterCanvasViewState,
    layout: &ResponsePanelLayout,
    colors: &AnalogFilterCanvasColors,
) -> ResponsePanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 10.0, 160.0, 16.0),
        COPY_RESPONSE_TITLE,
        11.5,
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));

    let selected_idx = state.clamped_selected_node();
    for (idx, raw_node) in state.nodes.iter().enumerate() {
        let pill = layout.node_pill_rect(idx);
        let node = raw_node.sanitized();
        let is_selected = idx == selected_idx;
        let fill = if is_selected {
            colors.node_fill(idx)
        } else {
            colors.card_bg
        };
        let stroke = if is_selected {
            colors.node_accent(idx)
        } else if node.enabled {
            colors.control_border
        } else {
            colors.border_subtle
        };
        let text_color = if is_selected {
            colors.node_label_on_fill(idx)
        } else if node.enabled {
            colors.text_primary
        } else {
            colors.text_disabled
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: AnalogFilterCanvasColors::draw2d(fill),
            stroke: AnalogFilterCanvasColors::draw2d(stroke),
            stroke_width: if is_selected { 1.4 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 8.0,
                pill.origin.y + 3.0,
                pill.size.x - 12.0,
                14.0,
            ),
            node_name_zh(idx),
            9.5,
            AnalogFilterCanvasColors::draw2d(text_color),
        ));
    }

    let legend_x = (pr.origin.x + pr.size.x - 210.0).max(pr.origin.x + 460.0);
    let legend_y = pr.origin.y + 18.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x, legend_y),
        end: Vec2::new(legend_x + 16.0, legend_y),
        color: AnalogFilterCanvasColors::draw2d(colors.response_curve),
        width: 2.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 20.0, pr.origin.y + 11.0, 74.0, 14.0),
        COPY_RESPONSE_LEGEND_TOTAL,
        9.0,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x + 100.0, legend_y),
        end: Vec2::new(legend_x + 116.0, legend_y),
        color: AnalogFilterCanvasColors::draw2d(colors.mod_arc),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 120.0, pr.origin.y + 11.0, 82.0, 14.0),
        COPY_RESPONSE_LEGEND_MOD,
        9.0,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.plot_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (i, &hz) in FREQ_GRID_HZ.iter().enumerate() {
        let gx = layout.freq_to_x(hz);
        if i > 0 && i + 1 < FREQ_GRID_HZ.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(gx, plot.origin.y + 1.0),
                end: Vec2::new(gx, plot.origin.y + plot.size.y - 1.0),
                color: AnalogFilterCanvasColors::draw2d_alpha(colors.grid_minor, 130),
                width: 0.8,
                opacity: 1.0,
            });
        }
        let label_w = 46.0_f32;
        let label_x =
            (gx - label_w * 0.5).clamp(pr.origin.x + 6.0, pr.origin.x + pr.size.x - label_w - 6.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, plot.origin.y + plot.size.y + 4.0, label_w, 14.0),
            COPY_FREQ_TICKS[i],
            8.5,
            AnalogFilterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    for (i, &db) in DB_GRID_VALUES.iter().enumerate() {
        let gy = layout.db_to_y(db);
        let is_zero = db.abs() < 0.01;
        if i > 0 && i + 1 < DB_GRID_VALUES.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x + 1.0, gy),
                end: Vec2::new(plot.origin.x + plot.size.x - 1.0, gy),
                color: AnalogFilterCanvasColors::draw2d_alpha(
                    if is_zero {
                        colors.grid_major
                    } else {
                        colors.grid_minor
                    },
                    if is_zero { 200 } else { 120 },
                ),
                width: if is_zero { 1.1 } else { 0.8 },
                opacity: 1.0,
            });
        }
        let label_y = (gy - 7.0).clamp(plot.origin.y, plot.origin.y + plot.size.y - 13.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(pr.origin.x + 6.0, label_y, 48.0, 13.0),
            COPY_DB_TICKS[i],
            8.5,
            AnalogFilterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let zero_y = layout.db_to_y(0.0);
    let col_step = 2_usize;
    let col_w = (plot.size.x / ((ANAFILT_CANVAS_RESPONSE_BINS / col_step) as f32)).max(2.0);
    let mut i = 0_usize;
    while i < ANAFILT_CANVAS_RESPONSE_BINS {
        let norm = i as f32 / (ANAFILT_CANVAS_RESPONSE_BINS - 1) as f32;
        let x = plot.origin.x + norm * plot.size.x;
        let y = layout.db_to_y(state.combined_response_db[i]);
        let top = y.min(zero_y);
        let h = (y - zero_y).abs().max(1.0);
        let clamped_w = col_w.min((plot.origin.x + plot.size.x - x).max(1.0));
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, top, clamped_w, h),
            fill: AnalogFilterCanvasColors::draw2d_alpha(colors.response_fill, 44),
            stroke: AnalogFilterCanvasColors::draw2d_alpha(colors.response_fill, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        i += col_step;
    }

    let mut response_segments = 0_usize;
    for idx in 0..(ANAFILT_CANVAS_RESPONSE_BINS - 1) {
        let t0 = idx as f32 / (ANAFILT_CANVAS_RESPONSE_BINS - 1) as f32;
        let t1 = (idx + 1) as f32 / (ANAFILT_CANVAS_RESPONSE_BINS - 1) as f32;
        let p0 = Vec2::new(
            plot.origin.x + t0 * plot.size.x,
            layout.db_to_y(state.combined_response_db[idx]),
        );
        let p1 = Vec2::new(
            plot.origin.x + t1 * plot.size.x,
            layout.db_to_y(state.combined_response_db[idx + 1]),
        );
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: AnalogFilterCanvasColors::draw2d(colors.response_curve),
            width: 2.2,
            opacity: 1.0,
        });
        response_segments += 1;
    }

    let mut rendered_nodes = 0_usize;
    for (idx, raw_node) in state.nodes.iter().enumerate() {
        let node = raw_node.sanitized();
        let is_selected = idx == selected_idx;
        let center = layout.node_handle_center(node.cutoff_hz, node.resonance);
        let eff_x = layout.freq_to_x(node.effective_cutoff_hz);
        let node_color = if node.enabled {
            colors.node_accent(idx)
        } else {
            colors.text_disabled
        };

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center.x, plot.origin.y + plot.size.y - 2.0),
            end: Vec2::new(center.x, center.y),
            color: AnalogFilterCanvasColors::draw2d_alpha(
                node_color,
                if is_selected { 170 } else { 90 },
            ),
            width: if is_selected { 1.4 } else { 0.9 },
            opacity: 1.0,
        });

        if (eff_x - center.x).abs() > 2.0 {
            cmds.push(Draw2dCommand::Line {
                start: center,
                end: Vec2::new(eff_x, center.y),
                color: AnalogFilterCanvasColors::draw2d(colors.mod_arc),
                width: if is_selected { 2.6 } else { 1.8 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(eff_x, center.y),
                radius: 3.5,
                fill: AnalogFilterCanvasColors::draw2d(colors.mod_arc),
                stroke: AnalogFilterCanvasColors::draw2d(colors.canvas_bg),
                stroke_width: 0.8,
                opacity: 1.0,
            });
        }

        let outer_r = if is_selected { 11.0_f32 } else { 8.5_f32 };
        let inner_r = if is_selected { 7.5_f32 } else { 5.5_f32 };
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: outer_r,
            fill: AnalogFilterCanvasColors::draw2d_alpha(
                node_color,
                if is_selected { 85 } else { 45 },
            ),
            stroke: AnalogFilterCanvasColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                node_color
            }),
            stroke_width: if is_selected { 1.8 } else { 1.2 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: inner_r,
            fill: AnalogFilterCanvasColors::draw2d(colors.node_fill(idx)),
            stroke: AnalogFilterCanvasColors::draw2d(node_color),
            stroke_width: 1.1,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x - 4.0, center.y - 6.0, 10.0, 12.0),
            node_badge_zh(idx),
            9.0,
            AnalogFilterCanvasColors::draw2d(colors.node_label_on_fill(idx)),
        ));

        if is_selected {
            let tag_w = 166.0_f32;
            let tag_h = 20.0_f32;
            let preferred_x =
                if center.x + outer_r + 8.0 + tag_w <= plot.origin.x + plot.size.x - 4.0 {
                    center.x + outer_r + 8.0
                } else {
                    (center.x - outer_r - 8.0 - tag_w).max(plot.origin.x + 4.0)
                };
            let tag_y = (center.y - tag_h * 0.5).clamp(
                plot.origin.y + 4.0,
                plot.origin.y + plot.size.y - tag_h - 4.0,
            );
            let tag_rect = Rect::new(preferred_x, tag_y, tag_w, tag_h);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: tag_rect,
                radii: [5.0; 4],
                fill: AnalogFilterCanvasColors::draw2d(colors.overlay_bg),
                stroke: AnalogFilterCanvasColors::draw2d(node_color),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            let readout = format_node_readout_zh(idx, node.cutoff_hz, node.resonance);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    tag_rect.origin.x + 6.0,
                    tag_rect.origin.y + 3.0,
                    tag_w - 10.0,
                    14.0,
                ),
                &readout,
                8.8,
                AnalogFilterCanvasColors::draw2d(colors.text_primary),
            ));
        }

        rendered_nodes += 1;
    }

    ResponsePanelStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        response_segments,
        rendered_nodes,
    }
}
