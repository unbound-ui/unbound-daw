use super::copy::{COPY_SEVERITY_BORDERLINE_KW, COPY_SEVERITY_PRIORITY_KW};

pub const CLINICAL_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const CLINICAL_LEDGER_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClinicalLedgerFilter {
    AllSites,
    NormalOnly,
    AbnormalOnly,
}

impl ClinicalLedgerFilter {
    pub const ALL: [Self; 3] = [Self::AllSites, Self::NormalOnly, Self::AbnormalOnly];

    #[must_use]
    pub fn matches_row(self, row: &ClinicalLedgerRowVm) -> bool {
        match self {
            Self::AllSites => true,
            Self::NormalOnly => !row.needs_review,
            Self::AbnormalOnly => row.needs_review,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClinicalLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for ClinicalLedgerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl ClinicalLedgerViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClinicalLedgerRowVm {
    pub observation_id: u64,
    pub site_label_zh: String,
    pub murmur_ratio: f32,
    pub wheeze_duty_pct: f32,
    pub crackle_count: f32,
    pub severity_label_zh: String,
    pub needs_review: bool,
}

impl ClinicalLedgerRowVm {
    #[must_use]
    pub fn is_priority(&self) -> bool {
        self.severity_label_zh.contains(COPY_SEVERITY_PRIORITY_KW)
    }

    #[must_use]
    pub fn is_borderline(&self) -> bool {
        !self.is_priority() && self.severity_label_zh.contains(COPY_SEVERITY_BORDERLINE_KW)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClinicalAuscultationLedgerViewState {
    pub archive_case_id: String,
    pub filter: ClinicalLedgerFilter,
    pub selected_observation_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<ClinicalLedgerRowVm>,
}

impl Default for ClinicalAuscultationLedgerViewState {
    fn default() -> Self {
        Self {
            archive_case_id: String::new(),
            filter: ClinicalLedgerFilter::AllSites,
            selected_observation_id: None,
            checksum_hex: String::new(),
            rows: Vec::new(),
        }
    }
}

impl ClinicalAuscultationLedgerViewState {
    #[must_use]
    pub fn summary_counts(&self) -> (usize, usize, usize, usize) {
        let mut normal_count = 0usize;
        let mut review_count = 0usize;
        let mut priority_count = 0usize;
        for row in &self.rows {
            if row.is_priority() {
                priority_count = priority_count.saturating_add(1);
                review_count = review_count.saturating_add(1);
            } else if row.needs_review {
                review_count = review_count.saturating_add(1);
            } else {
                normal_count = normal_count.saturating_add(1);
            }
        }
        (self.rows.len(), normal_count, review_count, priority_count)
    }

    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&ClinicalLedgerRowVm> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_row(row))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClinicalLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl ClinicalLedgerRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
