use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_matrix_harmonic_canvas_ui::copy::{
    COPY_BADGE_SELF_FEEDBACK, COPY_COL_CARRIER, COPY_LEGEND_CARRIER, COPY_LEGEND_FEEDBACK,
    COPY_LEGEND_NEG_MOD, COPY_LEGEND_POS_MOD, COPY_MATRIX_HINT, COPY_SECTION_MATRIX,
    format_carrier_pct_zh, mod_mode_short_zh, operator_short_zh,
};
use crate::views::fm_matrix_harmonic_canvas_ui::state::{
    FM_CANVAS_OPERATOR_COUNT, FM_MATRIX_DEPTH_MAX, FM_MATRIX_DEPTH_MIN, FmCanvasIntent,
    FmCanvasLayout, FmMatrixHarmonicCanvasState,
};
use crate::views::fm_matrix_harmonic_canvas_ui::theme_binding::FmCanvasColors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatrixGridStats {
    pub total_primitives: usize,
    pub rendered_cells: usize,
    pub rendered_carriers: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatrixGridLayout {
    pub panel_rect: Rect,
    pub row_select_rects: [Rect; FM_CANVAS_OPERATOR_COUNT],
    pub row_mode_rects: [Rect; FM_CANVAS_OPERATOR_COUNT],
    pub cell_rects: [[Rect; FM_CANVAS_OPERATOR_COUNT]; FM_CANVAS_OPERATOR_COUNT],
    pub carrier_rects: [Rect; FM_CANVAS_OPERATOR_COUNT],
    pub col_header_y: f32,
    pub legend_rect: Rect,
}

impl MatrixGridLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = panel_rect.origin.x;
        let py = panel_rect.origin.y;
        let pw = panel_rect.size.x;
        let ph = panel_rect.size.y;

        let inner_pad = 12.0_f32;
        let header_h = 34.0_f32;
        let col_hdr_h = 22.0_f32;
        let legend_h = 28.0_f32;

        let col_header_y = py + header_h;
        let grid_top = col_header_y + col_hdr_h + 4.0;
        let grid_bottom = (py + ph - inner_pad - legend_h - 6.0).max(grid_top + 120.0);
        let grid_h = (grid_bottom - grid_top).max(120.0);

        let left_label_w = 42.0_f32;
        let mode_btn_w = 42.0_f32;
        let left_gap = 4.0_f32;
        let carrier_gap = 8.0_f32;
        let carrier_w = (pw * 0.14).clamp(62.0, 84.0);

        let matrix_x = px + inner_pad + left_label_w + left_gap + mode_btn_w + left_gap;
        let matrix_w = (pw
            - inner_pad * 2.0
            - left_label_w
            - mode_btn_w
            - left_gap * 2.0
            - carrier_gap
            - carrier_w)
            .max(160.0);
        let carrier_x = matrix_x + matrix_w + carrier_gap;

        let cell_gap = 4.0_f32;
        let n = FM_CANVAS_OPERATOR_COUNT as f32;
        let cell_w = ((matrix_w - cell_gap * (n - 1.0)) / n).max(14.0);
        let cell_h = ((grid_h - cell_gap * (n - 1.0)) / n).max(14.0);

        let empty = Rect::new(px, py, 0.0, 0.0);
        let mut row_select_rects = [empty; FM_CANVAS_OPERATOR_COUNT];
        let mut row_mode_rects = [empty; FM_CANVAS_OPERATOR_COUNT];
        let mut cell_rects = [[empty; FM_CANVAS_OPERATOR_COUNT]; FM_CANVAS_OPERATOR_COUNT];
        let mut carrier_rects = [empty; FM_CANVAS_OPERATOR_COUNT];

        for row in 0..FM_CANVAS_OPERATOR_COUNT {
            let ry = grid_top + (row as f32) * (cell_h + cell_gap);
            row_select_rects[row] = Rect::new(px + inner_pad, ry, left_label_w, cell_h);
            row_mode_rects[row] = Rect::new(
                px + inner_pad + left_label_w + left_gap,
                ry,
                mode_btn_w,
                cell_h,
            );
            for (col, slot) in cell_rects[row].iter_mut().enumerate() {
                let cx = matrix_x + (col as f32) * (cell_w + cell_gap);
                *slot = Rect::new(cx, ry, cell_w, cell_h);
            }
            carrier_rects[row] = Rect::new(carrier_x, ry, carrier_w, cell_h);
        }

        let legend_rect = Rect::new(
            px + inner_pad,
            py + ph - inner_pad - legend_h,
            (pw - inner_pad * 2.0).max(80.0),
            legend_h,
        );

        Self {
            panel_rect,
            row_select_rects,
            row_mode_rects,
            cell_rects,
            carrier_rects,
            col_header_y,
            legend_rect,
        }
    }
}

pub fn push_matrix_grid(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMatrixHarmonicCanvasState,
    layout: &MatrixGridLayout,
    colors: &FmCanvasColors,
) -> MatrixGridStats {
    let start_len = cmds.len();
    let px = layout.panel_rect.origin.x;
    let py = layout.panel_rect.origin.y;
    let pw = layout.panel_rect.size.x;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.panel_rect,
        radii: [8.0; 4],
        fill: FmCanvasColors::draw2d(colors.panel_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(px + 12.0, py + 9.0, 140.0, 18.0),
        COPY_SECTION_MATRIX,
        13.0,
        FmCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(px + pw - 216.0, py + 11.0, 204.0, 14.0),
        COPY_MATRIX_HINT,
        10.0,
        FmCanvasColors::draw2d(colors.text_secondary),
    ));

    for col in 0..FM_CANVAS_OPERATOR_COUNT {
        let cell = layout.cell_rects[0][col];
        let is_hover_col = state
            .hovered_cell
            .is_some_and(|(_, hc)| usize::from(hc) == col);
        let col_color = if is_hover_col {
            colors.accent_primary
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 2.0,
                layout.col_header_y + 3.0,
                cell.size.x,
                16.0,
            ),
            operator_short_zh(col as u8),
            10.5,
            FmCanvasColors::draw2d(col_color),
        ));
    }

    let carrier0 = layout.carrier_rects[0];
    cmds.push(Draw2dCommand::text(
        Rect::new(
            carrier0.origin.x + 2.0,
            layout.col_header_y + 3.0,
            carrier0.size.x,
            16.0,
        ),
        COPY_COL_CARRIER,
        10.5,
        FmCanvasColors::draw2d(colors.carrier_accent),
    ));

    for row in 0..FM_CANVAS_OPERATOR_COUNT {
        let sel_rect = layout.row_select_rects[row];
        let is_selected = usize::from(state.selected_operator) == row;
        let is_hover_row = state
            .hovered_cell
            .is_some_and(|(hr, _)| usize::from(hr) == row);
        let op_accent = colors.operator_accents[row];
        let row_fill = if is_selected {
            op_accent
        } else if is_hover_row {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let row_stroke = if is_selected {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let row_text = if is_selected {
            colors.best_readable_text_on(op_accent)
        } else if state.operator_enabled[row] {
            colors.text_primary
        } else {
            colors.text_disabled
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: sel_rect,
            radii: [5.0; 4],
            fill: FmCanvasColors::draw2d(row_fill),
            stroke: FmCanvasColors::draw2d(row_stroke),
            stroke_width: if is_selected { 1.5 } else { 0.8 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                sel_rect.origin.x + 6.0,
                sel_rect.origin.y + (sel_rect.size.y - 14.0) * 0.5,
                (sel_rect.size.x - 10.0).max(16.0),
                14.0,
            ),
            operator_short_zh(row as u8),
            11.0,
            FmCanvasColors::draw2d(row_text),
        ));

        let level_norm = state.operator_levels[row].clamp(0.0, 1.0);
        let lvl_h = 3.0_f32;
        let lvl_w = ((sel_rect.size.x - 8.0) * level_norm).max(2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                sel_rect.origin.x + 4.0,
                sel_rect.origin.y + sel_rect.size.y - lvl_h - 3.0,
                lvl_w,
                lvl_h,
            ),
            fill: FmCanvasColors::draw2d(if is_selected { row_text } else { op_accent }),
            stroke: FmCanvasColors::draw2d(if is_selected { row_text } else { op_accent }),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let mode_rect = layout.row_mode_rects[row];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mode_rect,
            radii: [5.0; 4],
            fill: FmCanvasColors::draw2d(colors.card_bg),
            stroke: FmCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mode_rect.origin.x + 5.0,
                mode_rect.origin.y + (mode_rect.size.y - 13.0) * 0.5,
                (mode_rect.size.x - 8.0).max(16.0),
                14.0,
            ),
            mod_mode_short_zh(state.operator_modes[row]),
            10.0,
            FmCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let mut rendered_cells = 0usize;
    for row in 0..FM_CANVAS_OPERATOR_COUNT {
        for col in 0..FM_CANVAS_OPERATOR_COUNT {
            let rect = layout.cell_rects[row][col];
            let is_diag = row == col;
            let is_hovered = state.hovered_cell == Some((row as u8, col as u8));
            let is_crosshair = state
                .hovered_cell
                .is_some_and(|(hr, hc)| usize::from(hr) == row || usize::from(hc) == col);

            let cell_bg = if is_hovered {
                colors.selection_fill
            } else if is_crosshair {
                colors.overlay_bg
            } else {
                colors.card_bg
            };
            let cell_stroke = if is_hovered {
                colors.focus_ring
            } else if is_diag {
                colors.matrix_feedback_accent
            } else if is_crosshair {
                colors.selection_border
            } else {
                colors.border_subtle
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [4.0; 4],
                fill: FmCanvasColors::draw2d(cell_bg),
                stroke: FmCanvasColors::draw2d(cell_stroke),
                stroke_width: if is_hovered || is_diag { 1.4 } else { 0.8 },
                opacity: 1.0,
            });

            let depth = if state.mod_depths[row][col].is_finite() {
                state.mod_depths[row][col].clamp(FM_MATRIX_DEPTH_MIN, FM_MATRIX_DEPTH_MAX)
            } else {
                0.0
            };
            let norm = (depth / FM_MATRIX_DEPTH_MAX).clamp(-1.0, 1.0);
            let inner_x = rect.origin.x + 4.0;
            let inner_w = (rect.size.x - 8.0).max(4.0);
            let mid_x = inner_x + inner_w * 0.5;
            let bar_h = (rect.size.y * 0.30).clamp(5.0, 12.0);
            let bar_y = rect.origin.y + rect.size.y - bar_h - 5.0;

            if norm.abs() > 0.02 {
                let half_w = inner_w * 0.5;
                let fill_w = (half_w * norm.abs()).max(2.0);
                let (bar_x, bar_color) = if norm >= 0.0 {
                    let c = if is_diag {
                        colors.matrix_feedback_accent
                    } else {
                        colors.matrix_pos_fill
                    };
                    (mid_x, c)
                } else {
                    (mid_x - fill_w, colors.matrix_neg_fill)
                };
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(bar_x, bar_y, fill_w, bar_h),
                    fill: FmCanvasColors::draw2d(bar_color),
                    stroke: FmCanvasColors::draw2d(bar_color),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }

            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(mid_x, bar_y - 1.0),
                end: Vec2::new(mid_x, bar_y + bar_h + 1.0),
                color: FmCanvasColors::draw2d(colors.border_strong),
                width: 1.0,
                opacity: 1.0,
            });

            if is_diag {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(rect.origin.x + rect.size.x - 7.0, rect.origin.y + 7.0),
                    radius: 3.0,
                    fill: FmCanvasColors::draw2d(colors.matrix_feedback_accent),
                    stroke: FmCanvasColors::draw2d(colors.matrix_feedback_accent),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                if rect.size.y >= 34.0 && row == usize::from(state.selected_operator) {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(
                            rect.origin.x + 3.0,
                            rect.origin.y + 3.0,
                            rect.size.x - 10.0,
                            12.0,
                        ),
                        COPY_BADGE_SELF_FEEDBACK,
                        8.5,
                        FmCanvasColors::draw2d(colors.text_primary),
                    ));
                }
            }
            rendered_cells += 1;
        }
    }

    let mut rendered_carriers = 0usize;
    for row in 0..FM_CANVAS_OPERATOR_COUNT {
        let rect = layout.carrier_rects[row];
        let mix = if state.carrier_mix[row].is_finite() {
            state.carrier_mix[row].clamp(0.0, 1.0)
        } else {
            0.0
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: FmCanvasColors::draw2d(colors.meter_track_bg),
            stroke: FmCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let fill_w = ((rect.size.x - 6.0) * mix).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 3.0,
                rect.origin.y + rect.size.y - 10.0,
                fill_w,
                6.0,
            ),
            radii: [3.0; 4],
            fill: FmCanvasColors::draw2d(colors.carrier_accent),
            stroke: FmCanvasColors::draw2d(colors.carrier_accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let pct_label = format_carrier_pct_zh(mix);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 10.0,
                14.0,
            ),
            &pct_label,
            10.0,
            FmCanvasColors::draw2d(colors.text_primary),
        ));
        rendered_carriers += 1;
    }

    let lx = layout.legend_rect.origin.x;
    let ly = layout.legend_rect.origin.y;
    let lw = layout.legend_rect.size.x;
    let item_w = (lw / 4.0).max(60.0);
    let legend_items = [
        (colors.matrix_pos_fill, COPY_LEGEND_POS_MOD),
        (colors.matrix_neg_fill, COPY_LEGEND_NEG_MOD),
        (colors.matrix_feedback_accent, COPY_LEGEND_FEEDBACK),
        (colors.carrier_accent, COPY_LEGEND_CARRIER),
    ];
    for (idx, (swatch, label)) in legend_items.iter().enumerate() {
        let ix = lx + (idx as f32) * item_w;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(ix, ly + 8.0, 10.0, 10.0),
            radii: [2.0; 4],
            fill: FmCanvasColors::draw2d(*swatch),
            stroke: FmCanvasColors::draw2d(*swatch),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(ix + 14.0, ly + 6.0, (item_w - 18.0).max(36.0), 14.0),
            *label,
            10.0,
            FmCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    MatrixGridStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        rendered_cells,
        rendered_carriers,
    }
}

#[must_use]
pub fn hit_test_matrix_grid(
    _state: &FmMatrixHarmonicCanvasState,
    layout: &MatrixGridLayout,
    x: f32,
    y: f32,
) -> Option<FmCanvasIntent> {
    for row in 0..FM_CANVAS_OPERATOR_COUNT {
        if FmCanvasLayout::rect_contains(layout.row_select_rects[row], x, y) {
            return Some(FmCanvasIntent::SelectOperator(row as u8));
        }
        if FmCanvasLayout::rect_contains(layout.row_mode_rects[row], x, y) {
            return Some(FmCanvasIntent::CycleOperatorModMode(row as u8));
        }
        let carrier_rect = layout.carrier_rects[row];
        if FmCanvasLayout::rect_contains(carrier_rect, x, y) {
            let span = carrier_rect.size.x.max(1.0);
            let mix = ((x - carrier_rect.origin.x) / span).clamp(0.0, 1.0);
            return Some(FmCanvasIntent::SetCarrierMix { op: row as u8, mix });
        }
        for (col, &cell) in layout.cell_rects[row].iter().enumerate() {
            if FmCanvasLayout::rect_contains(cell, x, y) {
                let span = cell.size.x.max(1.0);
                let norm = ((x - cell.origin.x) / span).clamp(0.0, 1.0);
                let depth = (FM_MATRIX_DEPTH_MIN
                    + norm * (FM_MATRIX_DEPTH_MAX - FM_MATRIX_DEPTH_MIN))
                    .clamp(FM_MATRIX_DEPTH_MIN, FM_MATRIX_DEPTH_MAX);
                return Some(FmCanvasIntent::SetMatrixDepth {
                    src: row as u8,
                    dst: col as u8,
                    depth,
                });
            }
        }
    }
    None
}
