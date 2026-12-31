use super::copy::{
    COPY_ACTION_COOLDOWN, COPY_ACTION_NOMINAL, COPY_ACTION_PATCH, COPY_ACTION_TRIM,
    COPY_CATEGORY_BRICK, COPY_CATEGORY_COATING, COPY_CATEGORY_FLAME, COPY_CATEGORY_RINGING,
    COPY_STATUS_APPROVED, COPY_STATUS_CLOSED, COPY_STATUS_PENDING, COPY_STATUS_URGENT,
};

pub const KILN_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const KILNFIRE_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const KILNFIRE_COMBINED_HARD_CAP: usize = 2400;
pub const MAX_VISIBLE_KILN_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KilnLedgerFilter {
    AllRecords,
    TrimAndAbove,
    PatchAndAbove,
    CooldownOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KilnLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnLedgerRowVm {
    pub record_id: u64,
    pub zone_label_zh: String,
    pub category_label_zh: String,
    pub action_label_zh: String,
    pub status_label_zh: String,
    pub severity_rank: u8,
    pub requires_cooldown: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnDispositionLedgerViewState {
    pub plant_unit_code: String,
    pub filter: KilnLedgerFilter,
    pub selected_record_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<KilnLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KilnLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KilnLedgerSummaryCounts {
    pub total: usize,
    pub trim: usize,
    pub patch: usize,
    pub cooldown: usize,
}

pub fn matches_filter(row: &KilnLedgerRowVm, filter: KilnLedgerFilter) -> bool {
    match filter {
        KilnLedgerFilter::AllRecords => true,
        KilnLedgerFilter::TrimAndAbove => row.severity_rank >= 1 || row.requires_cooldown,
        KilnLedgerFilter::PatchAndAbove => row.severity_rank >= 2 || row.requires_cooldown,
        KilnLedgerFilter::CooldownOnly => row.severity_rank >= 3 || row.requires_cooldown,
    }
}

pub fn filtered_rows(state: &KilnDispositionLedgerViewState) -> Vec<&KilnLedgerRowVm> {
    state
        .rows
        .iter()
        .filter(|row| matches_filter(row, state.filter))
        .collect()
}

pub fn summarize_kiln_counts(rows: &[KilnLedgerRowVm]) -> KilnLedgerSummaryCounts {
    let mut counts = KilnLedgerSummaryCounts {
        total: rows.len(),
        trim: 0,
        patch: 0,
        cooldown: 0,
    };
    for row in rows {
        if row.requires_cooldown || row.severity_rank >= 3 {
            counts.cooldown = counts.cooldown.saturating_add(1);
        } else if row.severity_rank == 2 {
            counts.patch = counts.patch.saturating_add(1);
        } else if row.severity_rank == 1 {
            counts.trim = counts.trim.saturating_add(1);
        }
    }
    counts
}

pub fn sample_kiln_ledger_state(row_count: usize) -> KilnDispositionLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let severity_rank = (idx % 4) as u8;
        let requires_cooldown = severity_rank >= 3;
        let zone_name = match idx % 4 {
            0 => "烧成带",
            1 => "过渡带",
            2 => "分解带",
            _ => "冷却带",
        };
        let category_label_zh = match severity_rank {
            0 => COPY_CATEGORY_FLAME,
            1 => COPY_CATEGORY_RINGING,
            2 => COPY_CATEGORY_COATING,
            _ => COPY_CATEGORY_BRICK,
        };
        let action_label_zh = match severity_rank {
            0 => COPY_ACTION_NOMINAL,
            1 => COPY_ACTION_TRIM,
            2 => COPY_ACTION_PATCH,
            _ => COPY_ACTION_COOLDOWN,
        };
        let status_label_zh = match severity_rank {
            0 => COPY_STATUS_CLOSED,
            1 => COPY_STATUS_APPROVED,
            2 => COPY_STATUS_PENDING,
            _ => COPY_STATUS_URGENT,
        };
        let ring_no = (idx % 18) + 1;
        rows.push(KilnLedgerRowVm {
            record_id: (idx as u64).saturating_add(1001),
            zone_label_zh: format!("{zone_name}·第{ring_no}环"),
            category_label_zh: String::from(category_label_zh),
            action_label_zh: String::from(action_label_zh),
            status_label_zh: String::from(status_label_zh),
            severity_rank,
            requires_cooldown,
        });
    }
    let selected_record_id = rows.first().map(|row| row.record_id);
    KilnDispositionLedgerViewState {
        plant_unit_code: String::from("华东二号回转窑"),
        filter: KilnLedgerFilter::AllRecords,
        selected_record_id,
        checksum_hex: String::from("0x7a4f19c8e2b603d5"),
        rows,
    }
}
