pub const MAGQUENCH_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const MAGQUENCH_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAGQUENCH_COMBINED_HARD_CAP: usize = 2400;
pub const MAX_RENDER_ROWS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagquenchLedgerFilter {
    AllEntries,
    HoldAndAbove,
    RampDownAndAbove,
    DumpOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagquenchLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MagquenchLedgerRowVm {
    pub entry_id: u64,
    pub sector_label_zh: String,
    pub current_label_zh: String,
    pub action_label_zh: String,
    pub status_label_zh: String,
    pub severity_rank: u8,
    pub requires_dump: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MagquenchLedgerViewState {
    pub facility_code: String,
    pub filter: MagquenchLedgerFilter,
    pub selected_entry_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<MagquenchLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MagquenchLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagquenchSeverityTone {
    Normal,
    Hold,
    RampDown,
    Dump,
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn row_matches_filter(row: &MagquenchLedgerRowVm, filter: MagquenchLedgerFilter) -> bool {
    match filter {
        MagquenchLedgerFilter::AllEntries => true,
        MagquenchLedgerFilter::HoldAndAbove => row.severity_rank >= 1 || row.requires_dump,
        MagquenchLedgerFilter::RampDownAndAbove => row.severity_rank >= 2 || row.requires_dump,
        MagquenchLedgerFilter::DumpOnly => row.requires_dump || row.severity_rank >= 3,
    }
}

pub fn classify_row_tone(row: &MagquenchLedgerRowVm) -> MagquenchSeverityTone {
    if row.requires_dump || row.severity_rank >= 3 {
        MagquenchSeverityTone::Dump
    } else if row.severity_rank == 2 {
        MagquenchSeverityTone::RampDown
    } else if row.severity_rank == 1 {
        MagquenchSeverityTone::Hold
    } else {
        MagquenchSeverityTone::Normal
    }
}

pub fn count_severity_tones(rows: &[MagquenchLedgerRowVm]) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for row in rows {
        match classify_row_tone(row) {
            MagquenchSeverityTone::Normal => counts[0] = counts[0].saturating_add(1),
            MagquenchSeverityTone::Hold => counts[1] = counts[1].saturating_add(1),
            MagquenchSeverityTone::RampDown => counts[2] = counts[2].saturating_add(1),
            MagquenchSeverityTone::Dump => counts[3] = counts[3].saturating_add(1),
        }
    }
    counts
}

pub fn format_entry_timestamp(entry_id: u64) -> String {
    let secs = entry_id % 86_400;
    let hour = secs / 3_600;
    let minute = (secs % 3_600) / 60;
    let second = secs % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}
