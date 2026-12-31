use super::copy::{
    COPY_GRADE_COHESION, COPY_GRADE_HALT, COPY_GRADE_NOMINAL, COPY_GRADE_WARNING,
    COPY_PHASE_FUNNEL, COPY_PHASE_LOADING, COPY_PHASE_MASS, COPY_PHASE_STATIC,
};

pub const SILO_ARCHING_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const SILOGRAIN_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_VISIBLE_ARCHING_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchingLedgerFilter {
    AllRecords,
    CohesionAndAbove,
    WarningAndAbove,
    HaltOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArchingLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArchingLedgerRowVm {
    pub record_id: u64,
    pub zone_label_zh: String,
    pub phase_label_zh: String,
    pub stick_slip_rate_per_min: f32,
    pub asymmetry_ratio: f32,
    pub grade_label_zh: String,
    pub severity_rank: u8,
    pub requires_halt: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SiloArchingLedgerViewState {
    pub depot_code: String,
    pub filter: ArchingLedgerFilter,
    pub selected_record_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<ArchingLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchingLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArchingSummaryCounts {
    pub total: usize,
    pub cohesion: usize,
    pub warning: usize,
    pub halt: usize,
}

pub fn matches_filter(row: &ArchingLedgerRowVm, filter: ArchingLedgerFilter) -> bool {
    match filter {
        ArchingLedgerFilter::AllRecords => true,
        ArchingLedgerFilter::CohesionAndAbove => row.severity_rank >= 1 || row.requires_halt,
        ArchingLedgerFilter::WarningAndAbove => row.severity_rank >= 2 || row.requires_halt,
        ArchingLedgerFilter::HaltOnly => row.severity_rank >= 3 || row.requires_halt,
    }
}

pub fn filtered_rows(state: &SiloArchingLedgerViewState) -> Vec<&ArchingLedgerRowVm> {
    state
        .rows
        .iter()
        .filter(|row| matches_filter(row, state.filter))
        .collect()
}

pub fn summarize_arching_counts(rows: &[ArchingLedgerRowVm]) -> ArchingSummaryCounts {
    let mut counts = ArchingSummaryCounts {
        total: rows.len(),
        cohesion: 0,
        warning: 0,
        halt: 0,
    };
    for row in rows {
        if row.requires_halt || row.severity_rank >= 3 {
            counts.halt = counts.halt.saturating_add(1);
        } else if row.severity_rank == 2 {
            counts.warning = counts.warning.saturating_add(1);
        } else if row.severity_rank == 1 {
            counts.cohesion = counts.cohesion.saturating_add(1);
        }
    }
    counts
}

pub fn sample_arching_ledger_state(row_count: usize) -> SiloArchingLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let severity_rank = (idx % 4) as u8;
        let requires_halt = severity_rank >= 3;
        let phase_label_zh = match idx % 4 {
            0 => COPY_PHASE_STATIC,
            1 => COPY_PHASE_LOADING,
            2 => COPY_PHASE_FUNNEL,
            _ => COPY_PHASE_MASS,
        };
        let grade_label_zh = match severity_rank {
            0 => COPY_GRADE_NOMINAL,
            1 => COPY_GRADE_COHESION,
            2 => COPY_GRADE_WARNING,
            _ => COPY_GRADE_HALT,
        };
        rows.push(ArchingLedgerRowVm {
            record_id: (idx as u64).saturating_add(1),
            zone_label_zh: format!("{}号筒仓第{}层", (idx % 16) + 1, (idx % 6) + 1),
            phase_label_zh: String::from(phase_label_zh),
            stick_slip_rate_per_min: 1.5 + ((idx % 24) as f32) * 0.85,
            asymmetry_ratio: 1.02 + ((idx % 18) as f32) * 0.045,
            grade_label_zh: String::from(grade_label_zh),
            severity_rank,
            requires_halt,
        });
    }
    let selected_record_id = rows.first().map(|row| row.record_id);
    SiloArchingLedgerViewState {
        depot_code: String::from("华北一号库"),
        filter: ArchingLedgerFilter::AllRecords,
        selected_record_id,
        checksum_hex: String::from("0x9e3779b97f4a7c15"),
        rows,
    }
}
