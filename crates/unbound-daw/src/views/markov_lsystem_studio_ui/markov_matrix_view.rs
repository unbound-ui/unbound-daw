use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::markov_lsystem_studio_ui::copy::{
    COPY_MARKOV_ACTIVE_EDGE, COPY_MARKOV_NORMALIZE_ALL, COPY_MARKOV_NORMALIZE_ROW,
    COPY_MARKOV_ORDER_FIRST, COPY_MARKOV_ORDER_SECOND, COPY_MARKOV_PAGE_HIGH, COPY_MARKOV_PAGE_LOW,
    COPY_MARKOV_ROW_SUM, COPY_MARKOV_SUBTITLE, COPY_MARKOV_TEMPERATURE, COPY_MARKOV_TITLE,
    format_cell_weight, format_percent, format_temperature, state_label,
};
use crate::views::markov_lsystem_studio_ui::theme_adapter::MarkovLSystemColors;
use crate::views::markov_lsystem_studio_ui::{
    MARKOV_MATRIX_MAX_PRIMITIVES, MARKOV_VISIBLE_WINDOW, MAX_MARKOV_STATES, MarkovLSystemProps,
    MarkovOrderMode,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkovMatrixLayout {
    pub panel_rect: Rect,
    pub order_btn_rect: Rect,
    pub page_low_rect: Rect,
    pub page_high_rect: Rect,
    pub normalize_row_rect: Rect,
    pub normalize_all_rect: Rect,
    pub grid_rect: Rect,
    pub cell_width: f32,
    pub cell_height: f32,
    pub temp_track_rect: Rect,
}

impl MarkovMatrixLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(200.0);

        let toolbar_y = rect.origin.y + 44.0;
        let btn_h = 24.0;
        let gap = 6.0;
        let order_w = 78.0;
        let page_w = 74.0;
        let norm_row_w = 74.0;
        let norm_all_w = 84.0;

        let order_btn_rect = Rect::new(inner_x, toolbar_y, order_w, btn_h);
        let page_low_rect = Rect::new(inner_x + order_w + gap, toolbar_y, page_w, btn_h);
        let page_high_rect = Rect::new(
            page_low_rect.origin.x + page_w + gap,
            toolbar_y,
            page_w,
            btn_h,
        );
        let normalize_all_x =
            (inner_x + inner_w - norm_all_w).max(page_high_rect.origin.x + page_w + gap);
        let normalize_all_rect = Rect::new(normalize_all_x, toolbar_y, norm_all_w, btn_h);
        let normalize_row_x =
            (normalize_all_x - gap - norm_row_w).max(page_high_rect.origin.x + page_w + gap);
        let normalize_row_rect = Rect::new(normalize_row_x, toolbar_y, norm_row_w, btn_h);

        let footer_h = 42.0;
        let footer_y = rect.origin.y + rect.size.y - pad - footer_h;
        let grid_top = toolbar_y + btn_h + 24.0;
        let label_col_w = 36.0;
        let sum_col_w = 42.0;
        let grid_x = inner_x + label_col_w;
        let grid_w = (inner_w - label_col_w - sum_col_w).max(160.0);
        let grid_h = (footer_y - 10.0 - grid_top).max(120.0);
        let grid_rect = Rect::new(grid_x, grid_top, grid_w, grid_h);

        let cell_width = grid_w / MARKOV_VISIBLE_WINDOW as f32;
        let cell_height = grid_h / MARKOV_VISIBLE_WINDOW as f32;

        let track_x = inner_x + 56.0;
        let track_w = (inner_w * 0.44).clamp(110.0, 260.0);
        let temp_track_rect = Rect::new(track_x, footer_y + 14.0, track_w, 12.0);

        Self {
            panel_rect: rect,
            order_btn_rect,
            page_low_rect,
            page_high_rect,
            normalize_row_rect,
            normalize_all_rect,
            grid_rect,
            cell_width,
            cell_height,
            temp_track_rect,
        }
    }

    #[must_use]
    pub fn cell_rect(&self, local_row: usize, local_col: usize) -> Rect {
        let inset = 1.5;
        Rect::new(
            self.grid_rect.origin.x + local_col as f32 * self.cell_width + inset,
            self.grid_rect.origin.y + local_row as f32 * self.cell_height + inset,
            (self.cell_width - inset * 2.0).max(4.0),
            (self.cell_height - inset * 2.0).max(4.0),
        )
    }

    #[must_use]
    pub fn hit_cell(&self, point: Vec2) -> Option<(usize, usize)> {
        if !rect_contains(self.grid_rect, point) {
            return None;
        }
        let col = ((point.x - self.grid_rect.origin.x) / self.cell_width).floor() as isize;
        let row = ((point.y - self.grid_rect.origin.y) / self.cell_height).floor() as isize;
        if (0..MARKOV_VISIBLE_WINDOW as isize).contains(&row)
            && (0..MARKOV_VISIBLE_WINDOW as isize).contains(&col)
        {
            Some((row as usize, col as usize))
        } else {
            None
        }
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn push_markov_matrix_commands(
    state: &MarkovLSystemProps,
    rect: Rect,
    colors: &MarkovLSystemColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let layout = MarkovMatrixLayout::compute(rect);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.panel_bg),
        stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 210.0, 18.0),
        COPY_MARKOV_TITLE,
        13.0,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 26.0,
            (rect.size.x - 24.0).max(160.0),
            14.0,
        ),
        COPY_MARKOV_SUBTITLE,
        9.5,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    let order_label = match state.markov_order {
        MarkovOrderMode::FirstOrder => COPY_MARKOV_ORDER_FIRST,
        MarkovOrderMode::SecondOrder => COPY_MARKOV_ORDER_SECOND,
    };
    push_pill_button(
        cmds,
        layout.order_btn_rect,
        order_label,
        state.markov_order == MarkovOrderMode::SecondOrder,
        colors,
    );

    let is_low_page = state.matrix_page_offset == 0;
    push_pill_button(
        cmds,
        layout.page_low_rect,
        COPY_MARKOV_PAGE_LOW,
        is_low_page,
        colors,
    );
    push_pill_button(
        cmds,
        layout.page_high_rect,
        COPY_MARKOV_PAGE_HIGH,
        !is_low_page,
        colors,
    );

    push_pill_button(
        cmds,
        layout.normalize_row_rect,
        COPY_MARKOV_NORMALIZE_ROW,
        false,
        colors,
    );
    push_pill_button(
        cmds,
        layout.normalize_all_rect,
        COPY_MARKOV_NORMALIZE_ALL,
        false,
        colors,
    );

    let page_offset = if state.matrix_page_offset >= MARKOV_VISIBLE_WINDOW {
        MARKOV_VISIBLE_WINDOW
    } else {
        0
    };

    for local_col in 0..MARKOV_VISIBLE_WINDOW {
        let state_idx = (page_offset + local_col).min(MAX_MARKOV_STATES - 1);
        let cx = layout.grid_rect.origin.x + local_col as f32 * layout.cell_width;
        let is_target_col = state.active_to_state == state_idx;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cx + 4.0,
                layout.grid_rect.origin.y - 16.0,
                (layout.cell_width - 4.0).max(16.0),
                14.0,
            ),
            state_label(state_idx),
            9.5,
            MarkovLSystemColors::draw2d(if is_target_col {
                colors.accent_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.grid_rect.origin.x + layout.grid_rect.size.x + 6.0,
            layout.grid_rect.origin.y - 16.0,
            36.0,
            14.0,
        ),
        COPY_MARKOV_ROW_SUM,
        9.5,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    for local_row in 0..MARKOV_VISIBLE_WINDOW {
        let row_idx = (page_offset + local_row).min(MAX_MARKOV_STATES - 1);
        let ry = layout.grid_rect.origin.y + local_row as f32 * layout.cell_height;
        let is_selected_row = state.selected_matrix_row == row_idx;
        let is_active_row = state.active_from_state == row_idx;

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                ry + (layout.cell_height * 0.5 - 6.0).max(2.0),
                32.0,
                14.0,
            ),
            state_label(row_idx),
            9.5,
            MarkovLSystemColors::draw2d(if is_active_row || is_selected_row {
                colors.accent_primary
            } else {
                colors.text_secondary
            }),
        ));

        for local_col in 0..MARKOV_VISIBLE_WINDOW {
            let col_idx = (page_offset + local_col).min(MAX_MARKOV_STATES - 1);
            let weight = state.matrix_weight(row_idx, col_idx);
            let cell_rect = layout.cell_rect(local_row, local_col);
            let is_active_edge =
                state.active_from_state == row_idx && state.active_to_state == col_idx;
            let is_selected_cell =
                state.selected_matrix_row == row_idx && state.selected_matrix_col == col_idx;

            let fill_color = colors.heat_cell_fill(weight);
            let stroke_color = if is_active_edge {
                colors.contour_cursor
            } else if is_selected_cell {
                colors.selection_border
            } else {
                colors.border_subtle
            };
            let stroke_w = if is_active_edge {
                2.0
            } else if is_selected_cell {
                1.5
            } else {
                0.7
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: cell_rect,
                radii: [3.0; 4],
                fill: MarkovLSystemColors::draw2d(fill_color),
                stroke: MarkovLSystemColors::draw2d(stroke_color),
                stroke_width: stroke_w,
                opacity: 1.0,
            });

            if weight >= 0.05 || is_active_edge || is_selected_cell {
                let text_color = colors.readable_text_on(fill_color);
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        cell_rect.origin.x + 3.0,
                        cell_rect.origin.y + (cell_rect.size.y * 0.5 - 6.0).max(2.0),
                        (cell_rect.size.x - 6.0).max(16.0),
                        13.0,
                    ),
                    format_cell_weight(weight),
                    9.0,
                    MarkovLSystemColors::draw2d(text_color),
                ));
            }
        }

        let row_sum = state.row_weight_sum(row_idx);
        let sum_normalized = (row_sum - 1.0).abs() <= 0.02;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.grid_rect.origin.x + layout.grid_rect.size.x + 6.0,
                ry + (layout.cell_height * 0.5 - 6.0).max(2.0),
                38.0,
                14.0,
            ),
            format_percent(row_sum.min(1.0)),
            9.0,
            MarkovLSystemColors::draw2d(if sum_normalized {
                colors.status_success
            } else {
                colors.status_warning
            }),
        ));
    }

    if state.active_from_state >= page_offset
        && state.active_from_state < page_offset + MARKOV_VISIBLE_WINDOW
        && state.active_to_state >= page_offset
        && state.active_to_state < page_offset + MARKOV_VISIBLE_WINDOW
    {
        let local_r = state.active_from_state - page_offset;
        let local_c = state.active_to_state - page_offset;
        let active_cell = layout.cell_rect(local_r, local_c);
        let start = Vec2::new(
            layout.grid_rect.origin.x - 4.0,
            active_cell.origin.y + active_cell.size.y * 0.5,
        );
        let end = Vec2::new(
            active_cell.origin.x + 4.0,
            active_cell.origin.y + active_cell.size.y * 0.5,
        );
        cmds.push(Draw2dCommand::Line {
            start,
            end,
            color: MarkovLSystemColors::draw2d(colors.contour_cursor),
            width: 1.8,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                active_cell.origin.x + active_cell.size.x - 5.0,
                active_cell.origin.y + 5.0,
            ),
            radius: 3.0,
            fill: MarkovLSystemColors::draw2d(colors.contour_cursor),
            stroke: MarkovLSystemColors::draw2d(colors.border_strong),
            stroke_width: 0.7,
            opacity: 1.0,
        });
    }

    let footer_y = layout.temp_track_rect.origin.y - 4.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, footer_y + 2.0, 44.0, 16.0),
        COPY_MARKOV_TEMPERATURE,
        10.5,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.temp_track_rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.meter_track),
        stroke: MarkovLSystemColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let temp_norm = ((state.temperature - 0.05) / (4.0 - 0.05)).clamp(0.0, 1.0);
    let fill_w = (layout.temp_track_rect.size.x * temp_norm).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            layout.temp_track_rect.origin.x,
            layout.temp_track_rect.origin.y,
            fill_w,
            layout.temp_track_rect.size.y,
        ),
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let thumb_x = layout.temp_track_rect.origin.x + fill_w;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            thumb_x,
            layout.temp_track_rect.origin.y + layout.temp_track_rect.size.y * 0.5,
        ),
        radius: 6.0,
        fill: MarkovLSystemColors::draw2d(colors.card_bg),
        stroke: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke_width: 1.8,
        opacity: 1.0,
    });

    let temp_text = format_temperature(state.temperature);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.temp_track_rect.origin.x + layout.temp_track_rect.size.x + 10.0,
            footer_y + 2.0,
            42.0,
            16.0,
        ),
        &temp_text,
        10.5,
        MarkovLSystemColors::draw2d(colors.lcd_digits),
    ));

    let edge_text = format!(
        "{} {} -> {}",
        COPY_MARKOV_ACTIVE_EDGE,
        state_label(state.active_from_state),
        state_label(state.active_to_state)
    );
    let edge_x = (layout.temp_track_rect.origin.x + layout.temp_track_rect.size.x + 56.0)
        .min(rect.origin.x + rect.size.x - 130.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            edge_x,
            footer_y + 2.0,
            (rect.origin.x + rect.size.x - 12.0 - edge_x).max(80.0),
            16.0,
        ),
        &edge_text,
        10.0,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= MARKOV_MATRIX_MAX_PRIMITIVES);
    count
}

fn push_pill_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    colors: &MarkovLSystemColors,
) {
    let fill = if active {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.selection_border
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(fill),
        stroke: MarkovLSystemColors::draw2d(stroke),
        stroke_width: if active { 1.3 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 5.0,
            (rect.size.x - 12.0).max(20.0),
            14.0,
        ),
        label,
        9.5,
        MarkovLSystemColors::draw2d(colors.readable_text_on(fill)),
    ));
}
