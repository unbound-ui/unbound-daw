pub const BEARING_REPORT_MAX_DRAW_COMMANDS: usize = 950;
pub const INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const BEARING_REPORT_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReportViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for ReportViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl ReportViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaultMatchRowVm {
    pub asset_id: String,
    pub fault_label_zh: String,
    pub harmonic_order: u8,
    pub expected_hz: f32,
    pub observed_hz: f32,
    pub error_pct: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BearingDiagReportViewState {
    pub active_asset_label: String,
    pub zone_a_count: usize,
    pub zone_b_count: usize,
    pub zone_c_count: usize,
    pub zone_d_count: usize,
    pub estimated_days_to_limit: Option<f32>,
    pub matches: Vec<FaultMatchRowVm>,
}

impl BearingDiagReportViewState {
    #[must_use]
    pub fn total_zone_count(&self) -> usize {
        self.zone_a_count
            .saturating_add(self.zone_b_count)
            .saturating_add(self.zone_c_count)
            .saturating_add(self.zone_d_count)
    }

    #[must_use]
    pub fn has_critical_zone(&self) -> bool {
        self.zone_d_count > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl ReportRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
