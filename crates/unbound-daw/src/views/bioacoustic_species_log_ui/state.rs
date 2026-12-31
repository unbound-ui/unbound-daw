use super::copy::{
    COPY_FILTER_ALL, COPY_FILTER_CONFIRMED, COPY_FILTER_PENDING, COPY_FILTER_REJECTED,
    COPY_STATE_UNCERTAIN,
};

pub const BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS: usize = 950;
pub const BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const BIOACOUSTIC_SPECIES_LOG_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeciesLogViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for SpeciesLogViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl SpeciesLogViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeciesLogFilter {
    All,
    PendingOnly,
    ConfirmedOnly,
    RejectedOnly,
}

impl SpeciesLogFilter {
    pub const ALL: [Self; 4] = [
        Self::All,
        Self::PendingOnly,
        Self::ConfirmedOnly,
        Self::RejectedOnly,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::All => COPY_FILTER_ALL,
            Self::PendingOnly => COPY_FILTER_PENDING,
            Self::ConfirmedOnly => COPY_FILTER_CONFIRMED,
            Self::RejectedOnly => COPY_FILTER_REJECTED,
        }
    }

    #[must_use]
    pub fn matches_state_label(self, state_label_zh: &str) -> bool {
        match self {
            Self::All => true,
            Self::PendingOnly => {
                state_label_zh == COPY_FILTER_PENDING || state_label_zh == COPY_STATE_UNCERTAIN
            }
            Self::ConfirmedOnly => state_label_zh == COPY_FILTER_CONFIRMED,
            Self::RejectedOnly => state_label_zh == COPY_FILTER_REJECTED,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeciesLogRowItem {
    pub record_id: u64,
    pub species_name_zh: String,
    pub timestamp_label: String,
    pub peak_freq_hz: f32,
    pub snr_db: f32,
    pub state_label_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BioacousticSpeciesLogViewState {
    pub filter: SpeciesLogFilter,
    pub selected_record_id: Option<u64>,
    pub rows: Vec<SpeciesLogRowItem>,
    pub alert_count: usize,
    pub checksum_hex: String,
}

impl Default for BioacousticSpeciesLogViewState {
    fn default() -> Self {
        Self {
            filter: SpeciesLogFilter::All,
            selected_record_id: None,
            rows: Vec::new(),
            alert_count: 0,
            checksum_hex: String::new(),
        }
    }
}

impl BioacousticSpeciesLogViewState {
    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&SpeciesLogRowItem> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_state_label(&row.state_label_zh))
            .collect()
    }

    #[must_use]
    pub fn count_by_filter(&self, filter: SpeciesLogFilter) -> usize {
        self.rows
            .iter()
            .filter(|row| filter.matches_state_label(&row.state_label_zh))
            .count()
    }

    #[must_use]
    pub fn selected_row(&self) -> Option<&SpeciesLogRowItem> {
        let target_id = self.selected_record_id?;
        self.rows.iter().find(|row| row.record_id == target_id)
    }

    pub fn apply_action(&mut self, action: BioacousticSpeciesLogAction) -> bool {
        match action {
            BioacousticSpeciesLogAction::ChangeFilter(next_filter) => {
                if self.filter == next_filter {
                    return false;
                }
                self.filter = next_filter;
                true
            }
            BioacousticSpeciesLogAction::SelectRecord(record_id) => {
                let exists = self.rows.iter().any(|row| row.record_id == record_id);
                if !exists || self.selected_record_id == Some(record_id) {
                    return false;
                }
                self.selected_record_id = Some(record_id);
                true
            }
            BioacousticSpeciesLogAction::ConfirmSelected => {
                self.update_selected_state_label(COPY_FILTER_CONFIRMED)
            }
            BioacousticSpeciesLogAction::RejectSelected => {
                self.update_selected_state_label(COPY_FILTER_REJECTED)
            }
            BioacousticSpeciesLogAction::MarkUncertainSelected => {
                self.update_selected_state_label(COPY_STATE_UNCERTAIN)
            }
        }
    }

    fn update_selected_state_label(&mut self, next_label: &str) -> bool {
        let Some(target_id) = self.selected_record_id else {
            return false;
        };
        for row in &mut self.rows {
            if row.record_id == target_id {
                if row.state_label_zh == next_label {
                    return false;
                }
                row.state_label_zh = String::from(next_label);
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BioacousticSpeciesLogAction {
    ChangeFilter(SpeciesLogFilter),
    SelectRecord(u64),
    ConfirmSelected,
    RejectSelected,
    MarkUncertainSelected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeciesLogRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub filtered_count: usize,
    pub within_budget: bool,
}

impl SpeciesLogRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            filtered_count: 0,
            within_budget: true,
        }
    }
}
