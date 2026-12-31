use super::copy::{
    COPY_FILTER_EXECUTING, COPY_FILTER_PENDING, COPY_FILTER_VERIFIED, COPY_MEASURE_BLAST_RELIEF,
    COPY_MEASURE_LARGE_DIAMETER, COPY_MEASURE_ROOF_PRESPLIT, COPY_MEASURE_WATER_INJECT,
};

pub const COALSEAM_W5_MAX_DRAW2D_OPS: usize = 950;
pub const COALSEAM_COMBINED_MAX_DRAW2D_OPS: usize = 2100;
pub const HOST_COMBINED_DRAW2D_CAP: usize = 2400;
pub const MAX_VISIBLE_COALSEAM_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalseamLedgerFilter {
    AllEntries,
    PendingOnly,
    ExecutingOnly,
    VerifiedClosedOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalseamRowStatus {
    Pending,
    Executing,
    VerifiedClosed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoalseamLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalseamLedgerRowVm {
    pub entry_id: u64,
    pub sector_label_zh: String,
    pub measure_label_zh: String,
    pub trigger_energy_joules: f64,
    pub status_label_zh: String,
    pub chain_valid: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalseamMitigationLedgerViewState {
    pub workface_code: String,
    pub filter: CoalseamLedgerFilter,
    pub selected_entry_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<CoalseamLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoalseamLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CoalseamLedgerSummaryCounts {
    pub total: usize,
    pub pending: usize,
    pub executing: usize,
    pub verified_closed: usize,
}

pub fn classify_row_status(status_label_zh: &str) -> CoalseamRowStatus {
    if status_label_zh.contains("闭环") || status_label_zh.contains("已复核") {
        CoalseamRowStatus::VerifiedClosed
    } else if status_label_zh.contains("执行") {
        CoalseamRowStatus::Executing
    } else {
        CoalseamRowStatus::Pending
    }
}

pub fn matches_filter(row: &CoalseamLedgerRowVm, filter: CoalseamLedgerFilter) -> bool {
    match filter {
        CoalseamLedgerFilter::AllEntries => true,
        CoalseamLedgerFilter::PendingOnly => {
            classify_row_status(&row.status_label_zh) == CoalseamRowStatus::Pending
        }
        CoalseamLedgerFilter::ExecutingOnly => {
            classify_row_status(&row.status_label_zh) == CoalseamRowStatus::Executing
        }
        CoalseamLedgerFilter::VerifiedClosedOnly => {
            classify_row_status(&row.status_label_zh) == CoalseamRowStatus::VerifiedClosed
        }
    }
}

pub fn filtered_rows(state: &CoalseamMitigationLedgerViewState) -> Vec<&CoalseamLedgerRowVm> {
    state
        .rows
        .iter()
        .filter(|row| matches_filter(row, state.filter))
        .collect()
}

pub fn summarize_coalseam_counts(rows: &[CoalseamLedgerRowVm]) -> CoalseamLedgerSummaryCounts {
    let mut counts = CoalseamLedgerSummaryCounts {
        total: rows.len(),
        pending: 0,
        executing: 0,
        verified_closed: 0,
    };
    for row in rows {
        match classify_row_status(&row.status_label_zh) {
            CoalseamRowStatus::Pending => counts.pending = counts.pending.saturating_add(1),
            CoalseamRowStatus::Executing => counts.executing = counts.executing.saturating_add(1),
            CoalseamRowStatus::VerifiedClosed => {
                counts.verified_closed = counts.verified_closed.saturating_add(1);
            }
        }
    }
    counts
}

pub fn sample_coalseam_ledger_state(row_count: usize) -> CoalseamMitigationLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let sector_label_zh = match idx % 4 {
            0 => format!("三盘区{}号顺槽超前段", (idx % 9) + 1),
            1 => format!("工作面中部{}号支架区", (idx % 12) + 18),
            2 => format!("回风巷{}号煤柱应力区", (idx % 8) + 1),
            _ => format!("切眼联巷{}号构造带", (idx % 6) + 1),
        };
        let measure_label_zh = match idx % 4 {
            0 => COPY_MEASURE_LARGE_DIAMETER,
            1 => COPY_MEASURE_BLAST_RELIEF,
            2 => COPY_MEASURE_WATER_INJECT,
            _ => COPY_MEASURE_ROOF_PRESPLIT,
        };
        let status_label_zh = match idx % 3 {
            0 => COPY_FILTER_PENDING,
            1 => COPY_FILTER_EXECUTING,
            _ => COPY_FILTER_VERIFIED,
        };
        let trigger_energy_joules = 12_500.0 + ((idx % 16) as f64) * 8_400.0;
        let chain_valid = idx % 11 != 10;
        rows.push(CoalseamLedgerRowVm {
            entry_id: (idx as u64).saturating_add(1001),
            sector_label_zh,
            measure_label_zh: String::from(measure_label_zh),
            trigger_energy_joules,
            status_label_zh: String::from(status_label_zh),
            chain_valid,
        });
    }
    let selected_entry_id = rows.first().map(|row| row.entry_id);
    CoalseamMitigationLedgerViewState {
        workface_code: String::from("三一〇二综放工作面"),
        filter: CoalseamLedgerFilter::AllEntries,
        selected_entry_id,
        checksum_hex: String::from("0x8a4f2c91e7b03d56"),
        rows,
    }
}
