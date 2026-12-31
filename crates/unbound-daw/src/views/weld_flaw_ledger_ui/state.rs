use super::copy::{COPY_VERDICT_EXCEED_KW, COPY_VERDICT_RECORD_KW, COPY_VERDICT_REJECT_KW};

pub const WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const ULTRANDT_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const WELD_FLAW_LEDGER_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeldLedgerFilter {
    All,
    AcceptableOnly,
    RecordableOnly,
    RejectedOnly,
}

impl WeldLedgerFilter {
    pub const ALL: [Self; 4] = [
        Self::All,
        Self::AcceptableOnly,
        Self::RecordableOnly,
        Self::RejectedOnly,
    ];

    #[must_use]
    pub fn matches_row(self, row: &WeldFlawRowVm) -> bool {
        let is_rejected = row.rejected
            || row.verdict_label_zh.contains(COPY_VERDICT_REJECT_KW)
            || row.verdict_label_zh.contains(COPY_VERDICT_EXCEED_KW);
        let is_recordable = !is_rejected && row.verdict_label_zh.contains(COPY_VERDICT_RECORD_KW);
        match self {
            Self::All => true,
            Self::AcceptableOnly => !is_rejected && !is_recordable,
            Self::RecordableOnly => is_recordable,
            Self::RejectedOnly => is_rejected,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeldLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for WeldLedgerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl WeldLedgerViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeldFlawRowVm {
    pub indication_id: u64,
    pub weld_seam_id: String,
    pub kind_label_zh: String,
    pub depth_mm: f32,
    pub length_mm: f32,
    pub relative_db_to_dac: f32,
    pub verdict_label_zh: String,
    pub review_label_zh: String,
    pub rejected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeldFlawLedgerViewState {
    pub work_order_code: String,
    pub standard_label_zh: String,
    pub filter: WeldLedgerFilter,
    pub selected_indication_id: Option<u64>,
    pub pass_count: usize,
    pub record_count: usize,
    pub reject_count: usize,
    pub checksum_hex: String,
    pub rows: Vec<WeldFlawRowVm>,
}

impl Default for WeldFlawLedgerViewState {
    fn default() -> Self {
        Self {
            work_order_code: String::new(),
            standard_label_zh: String::new(),
            filter: WeldLedgerFilter::All,
            selected_indication_id: None,
            pass_count: 0,
            record_count: 0,
            reject_count: 0,
            checksum_hex: String::new(),
            rows: Vec::new(),
        }
    }
}

impl WeldFlawLedgerViewState {
    #[must_use]
    pub fn total_count(&self) -> usize {
        self.pass_count
            .saturating_add(self.record_count)
            .saturating_add(self.reject_count)
    }

    #[must_use]
    pub fn has_rejected(&self) -> bool {
        self.reject_count > 0
    }

    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&WeldFlawRowVm> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_row(row))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeldLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl WeldLedgerRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
