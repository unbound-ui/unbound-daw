pub const AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_HEATMAP_RENDER_CELLS: usize = 900;
pub const MAX_HOTSPOTS_DISPLAY: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeroMapViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AeroHotspotVm {
    pub label_zh: String,
    pub norm_x: f32,
    pub norm_y: f32,
    pub level_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AeroAcousticMapViewState {
    pub campaign_name_zh: String,
    pub mach_number: f32,
    pub oaspl_db: f32,
    pub diagonal_removal_enabled: bool,
    pub tonal_alert_active: bool,
    pub dynamic_range_db: f32,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub normalized_cells: Vec<f32>,
    pub hotspots: Vec<AeroHotspotVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AeroMapRenderStats {
    pub total_commands: usize,
    pub cells_rendered: usize,
    pub within_budget: bool,
}

pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn sanitize_metric(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        min_val
    }
}

pub fn compute_grid_downsample_dims(cols: usize, rows: usize) -> (usize, usize) {
    if cols == 0 || rows == 0 {
        return (0, 0);
    }
    if cols.saturating_mul(rows) <= MAX_HEATMAP_RENDER_CELLS {
        return (cols, rows);
    }
    let ratio = (MAX_HEATMAP_RENDER_CELLS as f32) / ((cols as f32) * (rows as f32));
    let scale = ratio.sqrt();
    let mut draw_cols = ((cols as f32) * scale).floor() as usize;
    let mut draw_rows = ((rows as f32) * scale).floor() as usize;
    draw_cols = draw_cols.clamp(1, cols);
    draw_rows = draw_rows.clamp(1, rows);
    while draw_cols.saturating_mul(draw_rows) > MAX_HEATMAP_RENDER_CELLS {
        if draw_cols >= draw_rows && draw_cols > 1 {
            draw_cols -= 1;
        } else if draw_rows > 1 {
            draw_rows -= 1;
        } else {
            break;
        }
    }
    (draw_cols, draw_rows)
}

pub fn sample_downsampled_cell(
    state: &AeroAcousticMapViewState,
    draw_cols: usize,
    draw_rows: usize,
    out_col: usize,
    out_row: usize,
) -> f32 {
    let src_cols = state.grid_cols;
    let src_rows = state.grid_rows;
    if src_cols == 0 || src_rows == 0 || draw_cols == 0 || draw_rows == 0 {
        return 0.0;
    }
    let c0 = out_col.saturating_mul(src_cols) / draw_cols;
    let c1 = ((out_col + 1).saturating_mul(src_cols) / draw_cols)
        .max(c0 + 1)
        .min(src_cols);
    let r0 = out_row.saturating_mul(src_rows) / draw_rows;
    let r1 = ((out_row + 1).saturating_mul(src_rows) / draw_rows)
        .max(r0 + 1)
        .min(src_rows);

    let mut max_val: f32 = 0.0;
    let mut sum_val: f32 = 0.0;
    let mut count: usize = 0;
    for r in r0..r1 {
        let row_offset = r.saturating_mul(src_cols);
        for c in c0..c1 {
            let idx = row_offset.saturating_add(c);
            if let Some(&raw) = state.normalized_cells.get(idx) {
                let v = sanitize_unit(raw);
                if v > max_val {
                    max_val = v;
                }
                sum_val += v;
                count += 1;
            }
        }
    }
    if count == 0 {
        0.0
    } else {
        let mean_val = sum_val / (count as f32);
        (0.65 * max_val + 0.35 * mean_val).clamp(0.0, 1.0)
    }
}

pub fn ranked_hotspots(hotspots: &[AeroHotspotVm]) -> Vec<&AeroHotspotVm> {
    let mut sorted: Vec<&AeroHotspotVm> = hotspots.iter().collect();
    sorted.sort_by(|a, b| {
        let la = sanitize_metric(a.level_db, 0.0, 200.0);
        let lb = sanitize_metric(b.level_db, 0.0, 200.0);
        lb.total_cmp(&la)
    });
    sorted.truncate(MAX_HOTSPOTS_DISPLAY);
    sorted
}
