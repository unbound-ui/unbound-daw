use unbound_ui::math::Rect;

pub const DEFAULT_MIN_VIEWPORT_W: f32 = 360.0;
pub const DEFAULT_MIN_VIEWPORT_H: f32 = 240.0;
pub const DEFAULT_MAX_VIEWPORT_W: f32 = 7680.0;
pub const DEFAULT_MAX_VIEWPORT_H: f32 = 4320.0;
pub const NOISE_FLOOR_MIN_DBM: f32 = -120.0;
pub const NOISE_FLOOR_MAX_DBM: f32 = -20.0;
pub const DEFAULT_VIEWPORT_START_KHZ: u32 = 470_000;
pub const DEFAULT_VIEWPORT_END_KHZ: u32 = 698_000;

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumCarrierBadge {
    pub channel_id: String,
    pub label: String,
    pub freq_khz: u32,
    pub is_backup: bool,
    pub has_conflict: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumExclusionBlock {
    pub channel_number: u16,
    pub start_khz: u32,
    pub end_khz: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RfSpectrumViewModel {
    pub viewport_start_khz: u32,
    pub viewport_end_khz: u32,
    pub noise_threshold_dbm: f32,
    pub scan_trace_khz_dbm: Vec<(u32, f32)>,
    pub exclusions: Vec<SpectrumExclusionBlock>,
    pub imd_danger_khz: Vec<u32>,
    pub carriers: Vec<SpectrumCarrierBadge>,
    pub selected_channel_id: Option<String>,
}

impl Default for RfSpectrumViewModel {
    fn default() -> Self {
        Self {
            viewport_start_khz: DEFAULT_VIEWPORT_START_KHZ,
            viewport_end_khz: DEFAULT_VIEWPORT_END_KHZ,
            noise_threshold_dbm: -85.0,
            scan_trace_khz_dbm: Vec::new(),
            exclusions: Vec::new(),
            imd_danger_khz: Vec::new(),
            carriers: Vec::new(),
            selected_channel_id: None,
        }
    }
}

impl RfSpectrumViewModel {
    #[must_use]
    pub fn normalized_viewport(&self) -> (u32, u32) {
        if self.viewport_end_khz > self.viewport_start_khz {
            (self.viewport_start_khz, self.viewport_end_khz)
        } else {
            (DEFAULT_VIEWPORT_START_KHZ, DEFAULT_VIEWPORT_END_KHZ)
        }
    }

    #[must_use]
    pub fn sanitized_threshold_dbm(&self) -> f32 {
        sanitize_dbm(self.noise_threshold_dbm, -85.0)
    }

    #[must_use]
    pub fn conflict_count(&self) -> usize {
        self.carriers.iter().filter(|c| c.has_conflict).count()
    }

    #[must_use]
    pub fn backup_count(&self) -> usize {
        self.carriers.iter().filter(|c| c.is_backup).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub plot_card_rect: Rect,
    pub plot_rect: Rect,
    pub legend_rect: Rect,
    pub footer_rect: Rect,
}

impl SpectrumLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = sanitize_dim(width, 960.0, DEFAULT_MIN_VIEWPORT_W, DEFAULT_MAX_VIEWPORT_W);
        let h = sanitize_dim(
            height,
            420.0,
            DEFAULT_MIN_VIEWPORT_H,
            DEFAULT_MAX_VIEWPORT_H,
        );
        let pad = 12.0;
        let header_h = 44.0;
        let footer_h = 30.0;
        let legend_h = 26.0;
        let gap = 8.0;

        let inner_w = (w - pad * 2.0).max(200.0);
        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let plot_card_y = pad + header_h + gap;
        let footer_y = (h - pad - footer_h).max(plot_card_y + 120.0);
        let legend_y = (footer_y - gap - legend_h).max(plot_card_y + 84.0);
        let plot_card_h = (legend_y - gap - plot_card_y).max(80.0);
        let plot_card_rect = Rect::new(pad, plot_card_y, inner_w, plot_card_h);

        let axis_left = 68.0;
        let axis_right = 18.0;
        let axis_top = 24.0;
        let axis_bottom = 26.0;
        let plot_rect = Rect::new(
            plot_card_rect.origin.x + axis_left,
            plot_card_rect.origin.y + axis_top,
            (plot_card_rect.size.x - axis_left - axis_right).max(100.0),
            (plot_card_rect.size.y - axis_top - axis_bottom).max(40.0),
        );
        let legend_rect = Rect::new(pad, legend_y, inner_w, legend_h);
        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

        Self {
            root_rect,
            header_rect,
            plot_card_rect,
            plot_rect,
            legend_rect,
            footer_rect,
        }
    }
}

#[must_use]
pub fn sanitize_dim(value: f32, fallback: f32, min_val: f32, max_val: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        fallback.clamp(min_val, max_val)
    }
}

#[must_use]
pub fn sanitize_dbm(value: f32, fallback: f32) -> f32 {
    let base = if value.is_finite() { value } else { fallback };
    base.clamp(NOISE_FLOOR_MIN_DBM, NOISE_FLOOR_MAX_DBM)
}

#[must_use]
pub fn freq_to_x(freq_khz: u32, start_khz: u32, end_khz: u32, plot: Rect) -> f32 {
    let span = end_khz.saturating_sub(start_khz).max(1) as f64;
    let clamped = freq_khz.clamp(start_khz, end_khz) as f64;
    let ratio = ((clamped - start_khz as f64) / span).clamp(0.0, 1.0) as f32;
    plot.origin.x + ratio * plot.size.x
}

#[must_use]
pub fn dbm_to_y(dbm: f32, plot: Rect) -> f32 {
    let clamped = sanitize_dbm(dbm, NOISE_FLOOR_MIN_DBM);
    let norm = (clamped - NOISE_FLOOR_MIN_DBM) / (NOISE_FLOOR_MAX_DBM - NOISE_FLOOR_MIN_DBM);
    plot.origin.y + (1.0 - norm.clamp(0.0, 1.0)) * plot.size.y
}
