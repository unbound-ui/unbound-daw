pub const BESS_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const BESS_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const BESS_COMBINED_HARD_CAP: usize = 2400;
pub const MAX_RENDER_ROWS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BessLedgerFilter {
    AllEvents,
    CoolingAndAbove,
    IsolateAndAbove,
    SuppressionOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BessSafetyLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BessSafetyLedgerRowVm {
    pub event_id: u64,
    pub timestamp_ms: u64,
    pub rack_label_zh: String,
    pub peak_temp_label_zh: String,
    pub action_label_zh: String,
    pub status_label_zh: String,
    pub valve_pop_events: u32,
    pub severity_rank: u8,
    pub requires_suppression: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BessSafetyLedgerViewState {
    pub station_label_zh: String,
    pub filter: BessLedgerFilter,
    pub selected_event_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<BessSafetyLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BessSafetyLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BessSeverityTone {
    Normal,
    Cooling,
    Isolate,
    Suppression,
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn row_matches_filter(row: &BessSafetyLedgerRowVm, filter: BessLedgerFilter) -> bool {
    match filter {
        BessLedgerFilter::AllEvents => true,
        BessLedgerFilter::CoolingAndAbove => row.severity_rank >= 1 || row.requires_suppression,
        BessLedgerFilter::IsolateAndAbove => row.severity_rank >= 2 || row.requires_suppression,
        BessLedgerFilter::SuppressionOnly => row.requires_suppression || row.severity_rank >= 3,
    }
}

pub fn classify_row_tone(row: &BessSafetyLedgerRowVm) -> BessSeverityTone {
    if row.requires_suppression || row.severity_rank >= 3 {
        BessSeverityTone::Suppression
    } else if row.severity_rank == 2 {
        BessSeverityTone::Isolate
    } else if row.severity_rank == 1 {
        BessSeverityTone::Cooling
    } else {
        BessSeverityTone::Normal
    }
}

pub fn count_severity_tones(rows: &[BessSafetyLedgerRowVm]) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for row in rows {
        match classify_row_tone(row) {
            BessSeverityTone::Normal => counts[0] = counts[0].saturating_add(1),
            BessSeverityTone::Cooling => counts[1] = counts[1].saturating_add(1),
            BessSeverityTone::Isolate => counts[2] = counts[2].saturating_add(1),
            BessSeverityTone::Suppression => counts[3] = counts[3].saturating_add(1),
        }
    }
    counts
}

pub fn format_timestamp_ms(timestamp_ms: u64) -> String {
    let secs = (timestamp_ms / 1_000) % 86_400;
    let hour = secs / 3_600;
    let minute = (secs % 3_600) / 60;
    let second = secs % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}
