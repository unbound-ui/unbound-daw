use super::copy::{
    COPY_FILTER_ALL, COPY_FILTER_CONFIRMED, COPY_FILTER_ESCALATED, COPY_FILTER_PENDING,
    COPY_FILTER_REJECTED,
};

pub const SEISMIC_BULLETIN_MAX_DRAW_COMMANDS: usize = 950;
pub const INFRASOUND_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const SEISMIC_BULLETIN_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulletinViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for BulletinViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl BulletinViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletinFilter {
    All,
    PendingOnly,
    ConfirmedOnly,
    RejectedOnly,
    EscalatedOnly,
}

impl BulletinFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::PendingOnly,
        Self::ConfirmedOnly,
        Self::RejectedOnly,
        Self::EscalatedOnly,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::All => COPY_FILTER_ALL,
            Self::PendingOnly => COPY_FILTER_PENDING,
            Self::ConfirmedOnly => COPY_FILTER_CONFIRMED,
            Self::RejectedOnly => COPY_FILTER_REJECTED,
            Self::EscalatedOnly => COPY_FILTER_ESCALATED,
        }
    }

    #[must_use]
    pub fn matches_review_label(self, review_label_zh: &str) -> bool {
        match self {
            Self::All => true,
            Self::PendingOnly => review_label_zh == COPY_FILTER_PENDING,
            Self::ConfirmedOnly => review_label_zh == COPY_FILTER_CONFIRMED,
            Self::RejectedOnly => review_label_zh == COPY_FILTER_REJECTED,
            Self::EscalatedOnly => review_label_zh == COPY_FILTER_ESCALATED,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BulletinRowItem {
    pub event_id: u64,
    pub kind_label_zh: String,
    pub arrival_label: String,
    pub azimuth_deg: f32,
    pub peak_pressure_pa: f32,
    pub review_label_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeismicEventBulletinViewState {
    pub filter: BulletinFilter,
    pub selected_event_id: Option<u64>,
    pub rows: Vec<BulletinRowItem>,
    pub alert_count: usize,
    pub checksum_hex: String,
}

impl Default for SeismicEventBulletinViewState {
    fn default() -> Self {
        Self {
            filter: BulletinFilter::All,
            selected_event_id: None,
            rows: Vec::new(),
            alert_count: 0,
            checksum_hex: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeismicEventBulletinAction {
    ChangeFilter(BulletinFilter),
    SelectEvent(u64),
    ConfirmSelected,
    RejectSelected,
    EscalateSelected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulletinRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl BulletinRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}

#[must_use]
pub fn visible_rows(state: &SeismicEventBulletinViewState) -> Vec<&BulletinRowItem> {
    state
        .rows
        .iter()
        .filter(|row| {
            state
                .filter
                .matches_review_label(row.review_label_zh.as_str())
        })
        .collect()
}

pub fn apply_bulletin_action(
    state: &mut SeismicEventBulletinViewState,
    action: SeismicEventBulletinAction,
) -> bool {
    match action {
        SeismicEventBulletinAction::ChangeFilter(next_filter) => {
            if state.filter == next_filter {
                return false;
            }
            state.filter = next_filter;
            if let Some(selected_id) = state.selected_event_id {
                let still_visible = state.rows.iter().any(|row| {
                    row.event_id == selected_id
                        && next_filter.matches_review_label(row.review_label_zh.as_str())
                });
                if !still_visible {
                    state.selected_event_id = None;
                }
            }
            true
        }
        SeismicEventBulletinAction::SelectEvent(event_id) => {
            if !state.rows.iter().any(|row| row.event_id == event_id) {
                return false;
            }
            if state.selected_event_id == Some(event_id) {
                return false;
            }
            state.selected_event_id = Some(event_id);
            true
        }
        SeismicEventBulletinAction::ConfirmSelected => {
            set_selected_review_label(state, COPY_FILTER_CONFIRMED)
        }
        SeismicEventBulletinAction::RejectSelected => {
            set_selected_review_label(state, COPY_FILTER_REJECTED)
        }
        SeismicEventBulletinAction::EscalateSelected => {
            let changed = set_selected_review_label(state, COPY_FILTER_ESCALATED);
            if changed {
                state.alert_count = state.alert_count.saturating_add(1);
            }
            changed
        }
    }
}

fn set_selected_review_label(
    state: &mut SeismicEventBulletinViewState,
    next_label: &'static str,
) -> bool {
    let Some(selected_id) = state.selected_event_id else {
        return false;
    };
    let Some(row) = state
        .rows
        .iter_mut()
        .find(|item| item.event_id == selected_id)
    else {
        return false;
    };
    if row.review_label_zh == next_label {
        return false;
    }
    row.review_label_zh = String::from(next_label);
    true
}
