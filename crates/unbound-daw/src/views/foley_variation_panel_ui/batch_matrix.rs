use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foley_variation_panel_ui::copy::{
    COPY_EMPTY_MATRIX, COPY_PLAYING_BADGE, COPY_SECTION_BATCH_MATRIX, COPY_VERDICT_FAIL,
    COPY_VERDICT_PASS, COPY_VERDICT_WARN, format_lufs_readout, format_true_peak_readout,
    format_variation_index, verdict_label_zh,
};
use crate::views::foley_variation_panel_ui::state::{
    FoleyVariationPanelAction, FoleyVariationPanelState, MAX_DISPLAYED_MATRIX_VARIATIONS,
};
use crate::views::foley_variation_panel_ui::theme_bridge::FoleyVariationColors;

pub const MAX_BATCH_MATRIX_PRIMITIVES: usize = 460;
pub const MATRIX_GRID_COLS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchMatrixLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub header_y: f32,
    pub grid_top: f32,
    pub cols: usize,
    pub rows: usize,
    pub cell_w: f32,
    pub cell_h: f32,
    pub gap: f32,
}

impl BatchMatrixLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32, visible_count: usize) -> Self {
        let w = width.max(280.0);
        let h = height.max(180.0);
        let pad = 10.0;
        let header_y = pad;
        let grid_top = header_y + 22.0;
        let cols = MATRIX_GRID_COLS;
        let rows = visible_count.max(1).div_ceil(cols).min(8);
        let gap = 6.0;
        let avail_w = (w - pad * 2.0 - gap * (cols as f32 - 1.0)).max(160.0);
        let avail_h = (h - grid_top - pad - gap * (rows as f32 - 1.0)).max(40.0);
        let cell_w = (avail_w / cols as f32).max(40.0);
        let cell_h = (avail_h / rows as f32).clamp(24.0, 56.0);
        Self {
            width: w,
            height: h,
            header_y,
            grid_top,
            cols,
            rows,
            cell_w,
            cell_h,
            gap,
        }
    }

    #[must_use]
    pub fn cell_rect(&self, index: usize) -> Rect {
        let col = index % self.cols;
        let row = index / self.cols;
        let pad = 10.0;
        let x = pad + (col as f32) * (self.cell_w + self.gap);
        let y = self.grid_top + (row as f32) * (self.cell_h + self.gap);
        Rect::new(x, y, self.cell_w, self.cell_h)
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn build_batch_matrix_draw_commands(
    state: &FoleyVariationPanelState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let visible_count = state.visible_variation_count();
    let metrics = BatchMatrixLayoutMetrics::new(width, height, visible_count);
    let colors = FoleyVariationColors::for_theme(state.theme_id);
    let (pass_count, warn_count, fail_count) = state.verdict_counts();
    let mut cmds = Vec::with_capacity(visible_count * 6 + 4);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: FoleyVariationColors::draw2d(colors.card_bg),
        stroke: FoleyVariationColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(10.0, metrics.header_y, metrics.width - 20.0, 16.0),
        format!(
            "{COPY_SECTION_BATCH_MATRIX}（{visible_count} / {} 组） · {COPY_VERDICT_PASS} {pass_count} · {COPY_VERDICT_WARN} {warn_count} · {COPY_VERDICT_FAIL} {fail_count}",
            state.normalized_batch_count()
        ),
        10.5,
        FoleyVariationColors::draw2d(colors.text_primary),
    ));

    if visible_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(16.0, metrics.grid_top + 20.0, metrics.width - 32.0, 18.0),
            COPY_EMPTY_MATRIX,
            10.0,
            FoleyVariationColors::draw2d(colors.text_secondary),
        ));
        return cmds;
    }

    for (display_idx, cell) in state
        .variations
        .iter()
        .take(visible_count.min(MAX_DISPLAYED_MATRIX_VARIATIONS))
        .enumerate()
    {
        let rect = metrics.cell_rect(display_idx);
        let verdict_color = colors.verdict_color(cell.verdict_code);
        let fill = if cell.is_playing {
            colors.accent_selection_fill
        } else if cell.selected {
            colors.overlay_bg
        } else {
            colors.panel_bg
        };
        let stroke = if cell.is_playing {
            colors.focus_ring
        } else if cell.selected {
            colors.accent_selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: FoleyVariationColors::draw2d(fill),
            stroke: FoleyVariationColors::draw2d(stroke),
            stroke_width: if cell.is_playing { 1.75 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + 9.0, rect.origin.y + 10.0),
            radius: 3.25,
            fill: FoleyVariationColors::draw2d(verdict_color),
            stroke: FoleyVariationColors::draw2d(fill),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let header_label = if cell.is_playing {
            format!(
                "{} · {COPY_PLAYING_BADGE}",
                format_variation_index(cell.variation_index)
            )
        } else {
            format!(
                "{} · {}",
                format_variation_index(cell.variation_index),
                verdict_label_zh(cell.verdict_code)
            )
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 16.0,
                rect.origin.y + 3.5,
                rect.size.x - 20.0,
                12.0,
            ),
            header_label,
            8.5,
            FoleyVariationColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 15.5,
                rect.size.x - 12.0,
                11.0,
            ),
            format!(
                "{} · {}",
                format_lufs_readout(cell.lufs_value),
                format_true_peak_readout(cell.true_peak_dbtp)
            ),
            7.5,
            FoleyVariationColors::draw2d(colors.text_secondary),
        ));

        let bar_y = rect.origin.y + rect.size.y - 6.0;
        let bar_w = (rect.size.x - 12.0).max(20.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 6.0, bar_y, bar_w, 3.0),
            radii: [1.5; 4],
            fill: FoleyVariationColors::draw2d(colors.slider_track),
            stroke: FoleyVariationColors::draw2d(colors.slider_track),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let peak_norm = ((cell.true_peak_dbtp + 18.0) / 18.0).clamp(0.08, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 6.0, bar_y, bar_w * peak_norm, 3.0),
            radii: [1.5; 4],
            fill: FoleyVariationColors::draw2d(verdict_color),
            stroke: FoleyVariationColors::draw2d(verdict_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds
}

#[must_use]
pub fn hit_test_batch_matrix(
    state: &FoleyVariationPanelState,
    width: f32,
    height: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FoleyVariationPanelAction> {
    let visible_count = state.visible_variation_count();
    let metrics = BatchMatrixLayoutMetrics::new(width, height, visible_count);
    for (display_idx, cell) in state
        .variations
        .iter()
        .take(visible_count.min(MAX_DISPLAYED_MATRIX_VARIATIONS))
        .enumerate()
    {
        if contains_point(metrics.cell_rect(display_idx), pointer_x, pointer_y) {
            return Some(FoleyVariationPanelAction::AuditionVariationIndex(
                cell.variation_index,
            ));
        }
    }
    None
}
