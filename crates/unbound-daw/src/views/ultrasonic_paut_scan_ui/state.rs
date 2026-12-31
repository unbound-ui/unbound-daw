pub const ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_SECTOR_RENDER_BEAMS: usize = 32;
pub const MAX_SECTOR_RENDER_DEPTH: usize = 28;
pub const MAX_ASCAN_POLYLINE_POINTS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PautScanViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateOverlayVm {
    pub start_ratio: f32,
    pub end_ratio: f32,
    pub threshold_ratio: f32,
    pub triggered: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UltrasonicPautScanViewState {
    pub plan_name_zh: String,
    pub material_name_zh: String,
    pub thickness_mm: f32,
    pub active_angle_deg: f32,
    pub gate_a_peak_percent: f32,
    pub gate_b_peak_percent: f32,
    pub gate_a_tof_us: f32,
    pub coupling_lost: bool,
    pub sector_beam_count: usize,
    pub sector_depth_bins: usize,
    pub sector_cells: Vec<f32>,
    pub ascan_samples: Vec<f32>,
    pub gate_a_overlay: GateOverlayVm,
    pub gate_b_overlay: GateOverlayVm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PautScanRenderStats {
    pub total_commands: usize,
    pub sector_cells_rendered: usize,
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

pub fn compute_sector_downsample_dims(
    beam_count: usize,
    depth_bins: usize,
    cell_count: usize,
    max_cells: usize,
) -> (usize, usize) {
    if beam_count == 0 || depth_bins == 0 || cell_count == 0 || max_cells == 0 {
        return (0, 0);
    }
    let mut beams = beam_count.min(MAX_SECTOR_RENDER_BEAMS);
    let mut depths = depth_bins.min(MAX_SECTOR_RENDER_DEPTH);
    while beams.saturating_mul(depths) > max_cells {
        if beams >= depths && beams > 1 {
            beams -= 1;
        } else if depths > 1 {
            depths -= 1;
        } else {
            break;
        }
    }
    (beams, depths)
}

pub fn sample_sector_cell(
    state: &UltrasonicPautScanViewState,
    dst_beam: usize,
    dst_depth: usize,
    dst_beams: usize,
    dst_depths: usize,
) -> f32 {
    if state.sector_beam_count == 0
        || state.sector_depth_bins == 0
        || dst_beams == 0
        || dst_depths == 0
        || state.sector_cells.is_empty()
    {
        return 0.0;
    }
    let b0 = dst_beam.saturating_mul(state.sector_beam_count) / dst_beams;
    let b1 = ((dst_beam + 1).saturating_mul(state.sector_beam_count) / dst_beams)
        .max(b0 + 1)
        .min(state.sector_beam_count);
    let d0 = dst_depth.saturating_mul(state.sector_depth_bins) / dst_depths;
    let d1 = ((dst_depth + 1).saturating_mul(state.sector_depth_bins) / dst_depths)
        .max(d0 + 1)
        .min(state.sector_depth_bins);
    let mut peak = 0.0_f32;
    for b in b0..b1 {
        let beam_offset = b.saturating_mul(state.sector_depth_bins);
        for d in d0..d1 {
            let idx = beam_offset.saturating_add(d);
            if let Some(&val) = state.sector_cells.get(idx) {
                let s = sanitize_unit_value(val);
                if s > peak {
                    peak = s;
                }
            }
        }
    }
    peak
}

pub fn sample_ascan_bucket(samples: &[f32], dst_idx: usize, dst_len: usize) -> f32 {
    if samples.is_empty() || dst_len == 0 {
        return 0.0;
    }
    let s0 = dst_idx.saturating_mul(samples.len()) / dst_len;
    let s1 = ((dst_idx + 1).saturating_mul(samples.len()) / dst_len)
        .max(s0 + 1)
        .min(samples.len());
    let mut peak = 0.0_f32;
    for idx in s0..s1 {
        if let Some(&val) = samples.get(idx) {
            let s = sanitize_unit_value(val);
            if s > peak {
                peak = s;
            }
        }
    }
    peak
}
