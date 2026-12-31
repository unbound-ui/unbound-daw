use unbound_ui::math::Rect;

use crate::views::aoip_routing_matrix_ui::copy::{
    COPY_CH_CUE_MIX, COPY_CH_DRUM_BUS, COPY_CH_MASTER_L, COPY_CH_MASTER_R, COPY_CH_MON_L,
    COPY_CH_MON_R, COPY_CH_PGM_L, COPY_CH_PGM_R, COPY_CH_STEM_SYNC, COPY_CH_TALKBACK,
    COPY_CH_VOCAL_MAIN, COPY_DEFAULT_SNAPSHOT, COPY_ROOM_AIR_D, COPY_ROOM_CTRL_A, COPY_ROOM_LIVE_B,
    COPY_ROOM_MIX_C, COPY_VIEW_TITLE,
};

pub const AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET: usize = 1200;
pub const MAX_VISIBLE_ROWS: usize = 12;
pub const MAX_VISIBLE_COLS: usize = 12;

const FIXED_CHROME_PRIMITIVES: usize = 36;
const PRIMITIVES_PER_AXIS_ITEM: usize = 6;
const PRIMITIVES_PER_CELL: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixCellStatus {
    Unpatched,
    PatchedPrimary,
    PatchedSecondary,
    PatchedHitlessBoth,
    Muted,
    Locked,
    Fault,
}

impl MatrixCellStatus {
    pub const ALL: [Self; 7] = [
        Self::Unpatched,
        Self::PatchedPrimary,
        Self::PatchedSecondary,
        Self::PatchedHitlessBoth,
        Self::Muted,
        Self::Locked,
        Self::Fault,
    ];

    #[must_use]
    pub const fn is_patched(self) -> bool {
        !matches!(self, Self::Unpatched)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingMatrixAxisItem {
    pub index: u16,
    pub room_label_zh: String,
    pub channel_label_zh: String,
    pub primary_up: bool,
    pub secondary_up: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutingMatrixCellItem {
    pub row: u16,
    pub col: u16,
    pub status: MatrixCellStatus,
    pub gain_centidb: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AoipRoutingMatrixViewState {
    pub title_zh: &'static str,
    pub active_snapshot_zh: String,
    pub rows_tx: Vec<RoutingMatrixAxisItem>,
    pub cols_rx: Vec<RoutingMatrixAxisItem>,
    pub cells: Vec<RoutingMatrixCellItem>,
    pub viewport_row_offset: u16,
    pub viewport_col_offset: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutingMatrixDrawBudget {
    pub max_primitives: usize,
    pub estimated_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingMatrixHitRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub row: u16,
    pub col: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutingMatrixLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub legend_rect: Rect,
    pub corner_rect: Rect,
    pub rx_axis_rect: Rect,
    pub tx_axis_rect: Rect,
    pub grid_rect: Rect,
    pub footer_rect: Rect,
}

impl RoutingMatrixLayout {
    #[must_use]
    pub fn compute(bounds: (f32, f32, f32, f32)) -> Self {
        let bx = bounds.0;
        let by = bounds.1;
        let bw = bounds.2.max(360.0);
        let bh = bounds.3.max(240.0);
        let pad = 10.0_f32;
        let gap = 8.0_f32;

        let inner_x = bx + pad;
        let inner_w = (bw - pad * 2.0).max(320.0);

        let header_h = 44.0_f32;
        let legend_h = 28.0_f32;
        let footer_h = 26.0_f32;

        let header_rect = Rect::new(inner_x, by + pad, inner_w, header_h);
        let legend_rect = Rect::new(inner_x, header_rect.origin.y + header_h + gap, inner_w, legend_h);

        let body_y = legend_rect.origin.y + legend_h + gap;
        let footer_y = by + bh - pad - footer_h;
        let body_h = (footer_y - body_y - gap).max(110.0);

        let tx_axis_w = (inner_w * 0.22).clamp(132.0, 210.0);
        let rx_axis_h = 54.0_f32;

        let corner_rect = Rect::new(inner_x, body_y, tx_axis_w, rx_axis_h);
        let rx_axis_rect = Rect::new(
            inner_x + tx_axis_w + 4.0,
            body_y,
            (inner_w - tx_axis_w - 4.0).max(160.0),
            rx_axis_h,
        );
        let tx_axis_rect = Rect::new(
            inner_x,
            body_y + rx_axis_h + 4.0,
            tx_axis_w,
            (body_h - rx_axis_h - 4.0).max(48.0),
        );
        let grid_rect = Rect::new(
            rx_axis_rect.origin.x,
            tx_axis_rect.origin.y,
            rx_axis_rect.size.x,
            tx_axis_rect.size.y,
        );
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        Self {
            root_rect: Rect::new(bx, by, bw, bh),
            header_rect,
            legend_rect,
            corner_rect,
            rx_axis_rect,
            tx_axis_rect,
            grid_rect,
            footer_rect,
        }
    }
}

impl Default for AoipRoutingMatrixViewState {
    fn default() -> Self {
        Self::sample_demo()
    }
}

impl AoipRoutingMatrixViewState {
    #[must_use]
    pub fn new(active_snapshot_zh: impl Into<String>) -> Self {
        Self {
            title_zh: COPY_VIEW_TITLE,
            active_snapshot_zh: active_snapshot_zh.into(),
            rows_tx: Vec::new(),
            cols_rx: Vec::new(),
            cells: Vec::new(),
            viewport_row_offset: 0,
            viewport_col_offset: 0,
        }
    }

    #[must_use]
    pub fn sample_demo() -> Self {
        let rows_tx = vec![
            RoutingMatrixAxisItem {
                index: 0,
                room_label_zh: COPY_ROOM_CTRL_A.to_string(),
                channel_label_zh: COPY_CH_MASTER_L.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 1,
                room_label_zh: COPY_ROOM_CTRL_A.to_string(),
                channel_label_zh: COPY_CH_MASTER_R.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 2,
                room_label_zh: COPY_ROOM_CTRL_A.to_string(),
                channel_label_zh: COPY_CH_TALKBACK.to_string(),
                primary_up: true,
                secondary_up: false,
            },
            RoutingMatrixAxisItem {
                index: 3,
                room_label_zh: COPY_ROOM_LIVE_B.to_string(),
                channel_label_zh: COPY_CH_DRUM_BUS.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 4,
                room_label_zh: COPY_ROOM_LIVE_B.to_string(),
                channel_label_zh: COPY_CH_VOCAL_MAIN.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 5,
                room_label_zh: COPY_ROOM_MIX_C.to_string(),
                channel_label_zh: COPY_CH_STEM_SYNC.to_string(),
                primary_up: false,
                secondary_up: true,
            },
        ];

        let cols_rx = vec![
            RoutingMatrixAxisItem {
                index: 0,
                room_label_zh: COPY_ROOM_LIVE_B.to_string(),
                channel_label_zh: COPY_CH_CUE_MIX.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 1,
                room_label_zh: COPY_ROOM_MIX_C.to_string(),
                channel_label_zh: COPY_CH_MON_L.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 2,
                room_label_zh: COPY_ROOM_MIX_C.to_string(),
                channel_label_zh: COPY_CH_MON_R.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 3,
                room_label_zh: COPY_ROOM_AIR_D.to_string(),
                channel_label_zh: COPY_CH_PGM_L.to_string(),
                primary_up: true,
                secondary_up: true,
            },
            RoutingMatrixAxisItem {
                index: 4,
                room_label_zh: COPY_ROOM_AIR_D.to_string(),
                channel_label_zh: COPY_CH_PGM_R.to_string(),
                primary_up: true,
                secondary_up: false,
            },
            RoutingMatrixAxisItem {
                index: 5,
                room_label_zh: COPY_ROOM_AIR_D.to_string(),
                channel_label_zh: COPY_CH_STEM_SYNC.to_string(),
                primary_up: false,
                secondary_up: false,
            },
        ];

        let cells = vec![
            RoutingMatrixCellItem {
                row: 0,
                col: 1,
                status: MatrixCellStatus::PatchedHitlessBoth,
                gain_centidb: 0,
            },
            RoutingMatrixCellItem {
                row: 0,
                col: 3,
                status: MatrixCellStatus::Locked,
                gain_centidb: 0,
            },
            RoutingMatrixCellItem {
                row: 1,
                col: 2,
                status: MatrixCellStatus::PatchedHitlessBoth,
                gain_centidb: 0,
            },
            RoutingMatrixCellItem {
                row: 1,
                col: 4,
                status: MatrixCellStatus::PatchedPrimary,
                gain_centidb: -150,
            },
            RoutingMatrixCellItem {
                row: 2,
                col: 0,
                status: MatrixCellStatus::PatchedPrimary,
                gain_centidb: -600,
            },
            RoutingMatrixCellItem {
                row: 3,
                col: 1,
                status: MatrixCellStatus::Muted,
                gain_centidb: 0,
            },
            RoutingMatrixCellItem {
                row: 4,
                col: 3,
                status: MatrixCellStatus::PatchedHitlessBoth,
                gain_centidb: 120,
            },
            RoutingMatrixCellItem {
                row: 5,
                col: 5,
                status: MatrixCellStatus::Fault,
                gain_centidb: 0,
            },
            RoutingMatrixCellItem {
                row: 5,
                col: 2,
                status: MatrixCellStatus::PatchedSecondary,
                gain_centidb: 0,
            },
        ];

        Self {
            title_zh: COPY_VIEW_TITLE,
            active_snapshot_zh: COPY_DEFAULT_SNAPSHOT.to_string(),
            rows_tx,
            cols_rx,
            cells,
            viewport_row_offset: 0,
            viewport_col_offset: 0,
        }
    }

    #[must_use]
    pub fn visible_row_range(&self) -> (usize, usize) {
        let start = usize::from(self.viewport_row_offset).min(self.rows_tx.len());
        let end = start.saturating_add(MAX_VISIBLE_ROWS).min(self.rows_tx.len());
        (start, end)
    }

    #[must_use]
    pub fn visible_col_range(&self) -> (usize, usize) {
        let start = usize::from(self.viewport_col_offset).min(self.cols_rx.len());
        let end = start.saturating_add(MAX_VISIBLE_COLS).min(self.cols_rx.len());
        (start, end)
    }

    #[must_use]
    pub fn cell_at(&self, row: u16, col: u16) -> Option<RoutingMatrixCellItem> {
        self.cells
            .iter()
            .copied()
            .find(|cell| cell.row == row && cell.col == col)
    }

    #[must_use]
    pub fn status_at(&self, row: u16, col: u16) -> MatrixCellStatus {
        self.cell_at(row, col)
            .map_or(MatrixCellStatus::Unpatched, |cell| cell.status)
    }

    #[must_use]
    pub fn count_patched(&self) -> usize {
        self.cells
            .iter()
            .filter(|cell| cell.status.is_patched())
            .count()
    }

    #[must_use]
    pub fn count_by_status(&self, status: MatrixCellStatus) -> usize {
        self.cells
            .iter()
            .filter(|cell| cell.status == status)
            .count()
    }

    pub fn clamp_viewport(&mut self) {
        let max_row_offset = self.rows_tx.len().saturating_sub(MAX_VISIBLE_ROWS);
        let max_col_offset = self.cols_rx.len().saturating_sub(MAX_VISIBLE_COLS);
        self.viewport_row_offset = self
            .viewport_row_offset
            .min(match u16::try_from(max_row_offset) { Ok(v) => v, Err(_) => u16::MAX });
        self.viewport_col_offset = self
            .viewport_col_offset
            .min(match u16::try_from(max_col_offset) { Ok(v) => v, Err(_) => u16::MAX });
    }

    pub fn scroll_viewport(&mut self, delta_rows: i32, delta_cols: i32) {
        let next_row = i32::from(self.viewport_row_offset).saturating_add(delta_rows).max(0);
        let next_col = i32::from(self.viewport_col_offset).saturating_add(delta_cols).max(0);
        self.viewport_row_offset = match u16::try_from(next_row) { Ok(v) => v, Err(_) => u16::MAX };
        self.viewport_col_offset = match u16::try_from(next_col) { Ok(v) => v, Err(_) => u16::MAX };
        self.clamp_viewport();
    }

    pub fn set_cell_status(&mut self, row: u16, col: u16, status: MatrixCellStatus) {
        if let Some(existing) = self
            .cells
            .iter_mut()
            .find(|cell| cell.row == row && cell.col == col)
        {
            existing.status = status;
        } else {
            self.cells.push(RoutingMatrixCellItem {
                row,
                col,
                status,
                gain_centidb: 0,
            });
        }
    }

    pub fn toggle_cell_patch(&mut self, row: u16, col: u16) -> bool {
        let current = self.status_at(row, col);
        if current == MatrixCellStatus::Locked {
            return false;
        }
        let next = match current {
            MatrixCellStatus::Unpatched => MatrixCellStatus::PatchedHitlessBoth,
            MatrixCellStatus::PatchedPrimary
            | MatrixCellStatus::PatchedSecondary
            | MatrixCellStatus::PatchedHitlessBoth
            | MatrixCellStatus::Muted
            | MatrixCellStatus::Fault => MatrixCellStatus::Unpatched,
            MatrixCellStatus::Locked => MatrixCellStatus::Locked,
        };
        self.set_cell_status(row, col, next);
        true
    }
}

#[must_use]
pub fn estimate_routing_matrix_primitives(
    state: &AoipRoutingMatrixViewState,
) -> RoutingMatrixDrawBudget {
    let (r_start, r_end) = state.visible_row_range();
    let (c_start, c_end) = state.visible_col_range();
    let visible_rows = r_end.saturating_sub(r_start);
    let visible_cols = c_end.saturating_sub(c_start);

    let axis_primitives = visible_rows
        .saturating_add(visible_cols)
        .saturating_mul(PRIMITIVES_PER_AXIS_ITEM);
    let cell_primitives = visible_rows
        .saturating_mul(visible_cols)
        .saturating_mul(PRIMITIVES_PER_CELL);

    let estimated_primitives = FIXED_CHROME_PRIMITIVES
        .saturating_add(axis_primitives)
        .saturating_add(cell_primitives)
        .min(AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET);

    RoutingMatrixDrawBudget {
        max_primitives: AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET,
        estimated_primitives,
    }
}

#[must_use]
pub fn layout_routing_matrix_hit_rects(
    state: &AoipRoutingMatrixViewState,
    bounds: (f32, f32, f32, f32),
) -> Vec<RoutingMatrixHitRect> {
    let (r_start, r_end) = state.visible_row_range();
    let (c_start, c_end) = state.visible_col_range();
    let visible_rows = r_end.saturating_sub(r_start);
    let visible_cols = c_end.saturating_sub(c_start);

    if visible_rows == 0 || visible_cols == 0 {
        return Vec::new();
    }

    let layout = RoutingMatrixLayout::compute(bounds);
    let cell_gap = 2.0_f32;
    let total_gap_x = cell_gap * (visible_cols.saturating_sub(1) as f32);
    let total_gap_y = cell_gap * (visible_rows.saturating_sub(1) as f32);
    let cell_w = ((layout.grid_rect.size.x - total_gap_x) / (visible_cols as f32)).max(12.0);
    let cell_h = ((layout.grid_rect.size.y - total_gap_y) / (visible_rows as f32)).max(12.0);

    let mut rects = Vec::with_capacity(visible_rows.saturating_mul(visible_cols));
    for (vr, row_idx) in (r_start..r_end).enumerate() {
        let y = layout.grid_rect.origin.y + (vr as f32) * (cell_h + cell_gap);
        for (vc, col_idx) in (c_start..c_end).enumerate() {
            let x = layout.grid_rect.origin.x + (vc as f32) * (cell_w + cell_gap);
            rects.push(RoutingMatrixHitRect {
                x,
                y,
                w: cell_w,
                h: cell_h,
                row: match u16::try_from(row_idx) { Ok(v) => v, Err(_) => u16::MAX },
                col: match u16::try_from(col_idx) { Ok(v) => v, Err(_) => u16::MAX },
            });
        }
    }
    rects
}

#[must_use]
pub fn hit_test_routing_cell(
    rects: &[RoutingMatrixHitRect],
    px: f32,
    py: f32,
) -> Option<(u16, u16)> {
    rects
        .iter()
        .find(|rect| {
            px >= rect.x && px <= rect.x + rect.w && py >= rect.y && py <= rect.y + rect.h
        })
        .map(|rect| (rect.row, rect.col))
}
