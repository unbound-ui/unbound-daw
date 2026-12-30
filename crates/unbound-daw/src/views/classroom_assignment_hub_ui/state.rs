use serde::{Deserialize, Serialize};

use crate::views::classroom_assignment_hub_ui::copy::UI_COPY_CATALOG;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HubFilter {
    #[default]
    All,
    Active,
    NeedsRevision,
    Graded,
}

impl HubFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Active, Self::NeedsRevision, Self::Graded];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => UI_COPY_CATALOG.filter_all,
            Self::Active => UI_COPY_CATALOG.filter_active,
            Self::NeedsRevision => UI_COPY_CATALOG.filter_needs_revision,
            Self::Graded => UI_COPY_CATALOG.filter_graded,
        }
    }

    #[must_use]
    pub fn matches_row(self, row: &AssignmentHubRow) -> bool {
        match self {
            Self::All => true,
            Self::Active => row.final_score_bps.is_none() && row.unresolved_notes == 0,
            Self::NeedsRevision => row.unresolved_notes > 0,
            Self::Graded => row.final_score_bps.is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssignmentHubRow {
    pub assignment_id: String,
    pub title: String,
    pub due_label: String,
    pub status_label: String,
    pub final_score_bps: Option<u32>,
    pub unresolved_notes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RubricRowVm {
    pub criterion_id: String,
    pub title: String,
    pub awarded_points: u16,
    pub max_points: u16,
    pub weight_bps: u16,
}

impl RubricRowVm {
    #[must_use]
    pub fn weighted_score_bps(&self) -> u32 {
        if self.max_points == 0 {
            return 0;
        }
        let clamped_awarded = u64::from(self.awarded_points.min(self.max_points));
        let max_pts = u64::from(self.max_points);
        let weight = u64::from(self.weight_bps);
        let weighted = clamped_awarded.saturating_mul(weight) / max_pts;
        weighted.min(u64::from(u32::MAX)) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassroomAssignmentHubVm {
    pub filter: HubFilter,
    pub selected_assignment_id: Option<String>,
    pub rows: Vec<AssignmentHubRow>,
    pub rubric_rows: Vec<RubricRowVm>,
    pub summary_score_bps: u32,
    pub late_penalty_bps: u32,
    pub is_instructor_view: bool,
}

impl Default for ClassroomAssignmentHubVm {
    fn default() -> Self {
        Self {
            filter: HubFilter::All,
            selected_assignment_id: None,
            rows: Vec::new(),
            rubric_rows: Vec::new(),
            summary_score_bps: 0,
            late_penalty_bps: 0,
            is_instructor_view: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassroomHubAction {
    SelectAssignment(String),
    ChangeFilter(HubFilter),
    OpenReviewDrawer(String),
    RequestScoreUpdate {
        criterion_id: String,
        awarded_points: u16,
    },
    PublishGrade,
}

impl ClassroomAssignmentHubVm {
    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&AssignmentHubRow> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_row(row))
            .collect()
    }

    #[must_use]
    pub const fn effective_score_bps(&self) -> u32 {
        self.summary_score_bps.saturating_sub(self.late_penalty_bps)
    }

    #[must_use]
    pub fn rubric_weight_sum_bps(&self) -> u32 {
        self.rubric_rows.iter().fold(0u32, |acc, row| {
            acc.saturating_add(u32::from(row.weight_bps))
        })
    }

    pub fn recompute_summary_score(&mut self) {
        let total = self.rubric_rows.iter().fold(0u32, |acc, row| {
            acc.saturating_add(row.weighted_score_bps())
        });
        self.summary_score_bps = total.min(10_000);
    }

    #[must_use]
    pub fn apply_action(&mut self, action: ClassroomHubAction) -> bool {
        match action {
            ClassroomHubAction::SelectAssignment(assignment_id) => {
                if self
                    .rows
                    .iter()
                    .any(|row| row.assignment_id == assignment_id)
                {
                    self.selected_assignment_id = Some(assignment_id);
                    true
                } else {
                    false
                }
            }
            ClassroomHubAction::ChangeFilter(next_filter) => {
                self.filter = next_filter;
                if let Some(selected_id) = &self.selected_assignment_id {
                    let still_visible = self.rows.iter().any(|row| {
                        row.assignment_id == *selected_id && next_filter.matches_row(row)
                    });
                    if !still_visible {
                        self.selected_assignment_id = self
                            .rows
                            .iter()
                            .find(|row| next_filter.matches_row(row))
                            .map(|row| row.assignment_id.clone());
                    }
                }
                true
            }
            ClassroomHubAction::OpenReviewDrawer(assignment_id) => {
                if self
                    .rows
                    .iter()
                    .any(|row| row.assignment_id == assignment_id)
                {
                    self.selected_assignment_id = Some(assignment_id);
                    true
                } else {
                    false
                }
            }
            ClassroomHubAction::RequestScoreUpdate {
                criterion_id,
                awarded_points,
            } => {
                if !self.is_instructor_view {
                    return false;
                }
                let Some(row) = self
                    .rubric_rows
                    .iter_mut()
                    .find(|item| item.criterion_id == criterion_id)
                else {
                    return false;
                };
                row.awarded_points = awarded_points.min(row.max_points);
                self.recompute_summary_score();
                true
            }
            ClassroomHubAction::PublishGrade => {
                if !self.is_instructor_view {
                    return false;
                }
                let Some(selected_id) = self.selected_assignment_id.clone() else {
                    return false;
                };
                let effective = self.effective_score_bps();
                if let Some(target) = self
                    .rows
                    .iter_mut()
                    .find(|row| row.assignment_id == selected_id)
                {
                    target.final_score_bps = Some(effective);
                    target.status_label = UI_COPY_CATALOG.filter_graded.to_owned();
                    true
                } else {
                    false
                }
            }
        }
    }
}
