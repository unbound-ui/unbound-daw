pub const NVH_CAMPBELL_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_CAMPBELL_RENDER_COLS: usize = 32;
pub const MAX_CAMPBELL_RENDER_ROWS: usize = 32;
pub const MAX_ORDER_CURSORS_RENDERED: usize = 6;
pub const CAMPBELL_MIN_RPM_DEFAULT: f32 = 500.0;
pub const CAMPBELL_MAX_RPM_DEFAULT: f32 = 16000.0;
pub const CAMPBELL_MAX_FREQ_HZ_DEFAULT: f32 = 12800.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampbellViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderCursorVm {
    pub order_ratio: f32,
    pub label_zh: String,
    pub level_dbfs: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NvhCampbellViewState {
    pub vehicle_program: String,
    pub current_rpm: f32,
    pub dominant_order_label_zh: String,
    pub dominant_level_dbfs: f32,
    pub whine_alert_active: bool,
    pub rpm_rows: usize,
    pub freq_cols: usize,
    pub normalized_cells: Vec<f32>,
    pub order_cursors: Vec<OrderCursorVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CampbellRenderStats {
    pub total_commands: usize,
    pub cells_rendered: usize,
    pub within_budget: bool,
}

pub fn sanitize_unit_value(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn sanitize_metric(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn compute_downsample_dims(
    rpm_rows: usize,
    freq_cols: usize,
    cell_count: usize,
    max_cells: usize,
) -> (usize, usize) {
    if rpm_rows == 0 || freq_cols == 0 || cell_count == 0 || max_cells == 0 {
        return (0, 0);
    }
    let mut rows = rpm_rows.min(MAX_CAMPBELL_RENDER_ROWS);
    let mut cols = freq_cols.min(MAX_CAMPBELL_RENDER_COLS);
    while rows.saturating_mul(cols) > max_cells {
        if cols >= rows && cols > 1 {
            cols -= 1;
        } else if rows > 1 {
            rows -= 1;
        } else {
            break;
        }
    }
    (rows, cols)
}

pub fn sample_campbell_cell(
    state: &NvhCampbellViewState,
    dst_row: usize,
    dst_col: usize,
    dst_rows: usize,
    dst_cols: usize,
) -> f32 {
    if state.rpm_rows == 0
        || state.freq_cols == 0
        || dst_rows == 0
        || dst_cols == 0
        || state.normalized_cells.is_empty()
    {
        return 0.0;
    }
    let r0 = dst_row.saturating_mul(state.rpm_rows) / dst_rows;
    let r1 = ((dst_row + 1).saturating_mul(state.rpm_rows) / dst_rows)
        .max(r0 + 1)
        .min(state.rpm_rows);
    let c0 = dst_col.saturating_mul(state.freq_cols) / dst_cols;
    let c1 = ((dst_col + 1).saturating_mul(state.freq_cols) / dst_cols)
        .max(c0 + 1)
        .min(state.freq_cols);
    let mut peak = 0.0_f32;
    for r in r0..r1 {
        let row_offset = r.saturating_mul(state.freq_cols);
        for c in c0..c1 {
            let idx = row_offset.saturating_add(c);
            if let Some(&val) = state.normalized_cells.get(idx) {
                let s = sanitize_unit_value(val);
                if s > peak {
                    peak = s;
                }
            }
        }
    }
    peak
}

pub fn level_to_norm_bar(level_dbfs: f32) -> f32 {
    if !level_dbfs.is_finite() {
        return 0.0;
    }
    ((level_dbfs + 96.0) / 96.0).clamp(0.0, 1.0)
}
