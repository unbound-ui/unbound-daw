pub const HYDRO_LOFAR_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_WATERFALL_RENDER_COLS: usize = 32;
pub const MAX_WATERFALL_RENDER_ROWS: usize = 28;
pub const MAX_TONAL_MARKERS_RENDERED: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterfallViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TonalMarkerVm {
    pub frequency_hz: f32,
    pub amplitude_db: f32,
    pub label_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HydroLofarViewState {
    pub array_name: String,
    pub sound_speed_m_s: f32,
    pub beam_rms_dbfs: f32,
    pub snr_estimate_db: f32,
    pub transient_events: u32,
    pub bin_count: usize,
    pub row_count: usize,
    pub normalized_cells: Vec<f32>,
    pub tonal_markers: Vec<TonalMarkerVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LofarRenderStats {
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
    bin_count: usize,
    row_count: usize,
    cell_count: usize,
    max_cells: usize,
) -> (usize, usize) {
    if bin_count == 0 || row_count == 0 || cell_count == 0 || max_cells == 0 {
        return (0, 0);
    }
    let mut cols = bin_count.min(MAX_WATERFALL_RENDER_COLS);
    let mut rows = row_count.min(MAX_WATERFALL_RENDER_ROWS);
    while cols.saturating_mul(rows) > max_cells {
        if rows >= cols && rows > 1 {
            rows -= 1;
        } else if cols > 1 {
            cols -= 1;
        } else {
            break;
        }
    }
    (cols, rows)
}

pub fn sample_waterfall_cell(
    state: &HydroLofarViewState,
    dst_row: usize,
    dst_col: usize,
    dst_rows: usize,
    dst_cols: usize,
) -> f32 {
    if state.bin_count == 0
        || state.row_count == 0
        || dst_rows == 0
        || dst_cols == 0
        || state.normalized_cells.is_empty()
    {
        return 0.0;
    }
    let r0 = dst_row.saturating_mul(state.row_count) / dst_rows;
    let r1 = ((dst_row + 1).saturating_mul(state.row_count) / dst_rows)
        .max(r0 + 1)
        .min(state.row_count);
    let c0 = dst_col.saturating_mul(state.bin_count) / dst_cols;
    let c1 = ((dst_col + 1).saturating_mul(state.bin_count) / dst_cols)
        .max(c0 + 1)
        .min(state.bin_count);
    let mut peak = 0.0_f32;
    for r in r0..r1 {
        let row_offset = r.saturating_mul(state.bin_count);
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
