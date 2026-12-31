#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarHazardFilter {
    AllEvents,
    WatchAndAbove,
    WarningAndAbove,
    EmergencyOnly,
}

impl PolarHazardFilter {
    pub fn matches_row(self, row: &PolarHazardRowVm) -> bool {
        match self {
            Self::AllEvents => true,
            Self::WatchAndAbove => row.requires_evacuation || row.severity_rank >= 1,
            Self::WarningAndAbove => row.requires_evacuation || row.severity_rank >= 2,
            Self::EmergencyOnly => row.requires_evacuation || row.severity_rank >= 3,
        }
    }

    pub fn copy_key(self) -> &'static str {
        match self {
            Self::AllEvents => "filter_all",
            Self::WatchAndAbove => "filter_watch",
            Self::WarningAndAbove => "filter_warning",
            Self::EmergencyOnly => "filter_emergency",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarHazardLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl PolarHazardLedgerViewport {
    pub fn normalized(self) -> Self {
        let width = if self.width.is_finite() {
            self.width.clamp(640.0, 4096.0)
        } else {
            1280.0
        };
        let height = if self.height.is_finite() {
            self.height.clamp(420.0, 2160.0)
        } else {
            760.0
        };
        Self { width, height }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolarHazardRowVm {
    pub event_id: u64,
    pub station_label_zh: String,
    pub category_label_zh: String,
    pub dominant_freq_hz: f32,
    pub duration_s: f32,
    pub response_window_min: u16,
    pub severity_label_zh: String,
    pub severity_rank: u8,
    pub requires_evacuation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolarCryoHazardLedgerViewState {
    pub expedition_season_code: String,
    pub standard_label_zh: String,
    pub filter: PolarHazardFilter,
    pub selected_event_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<PolarHazardRowVm>,
}

impl PolarCryoHazardLedgerViewState {
    pub fn filtered_rows(&self) -> Vec<&PolarHazardRowVm> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_row(row))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolarHazardRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}
