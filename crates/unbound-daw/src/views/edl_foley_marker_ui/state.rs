pub const EDL_FOLEY_MARKER_PRIMITIVE_BUDGET: usize = 950;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum MarkerFilterKind {
    #[default]
    All,
    Footsteps,
    Cloth,
    Props,
    Impacts,
    UnconfirmedOnly,
}

impl MarkerFilterKind {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Footsteps,
        Self::Cloth,
        Self::Props,
        Self::Impacts,
        Self::UnconfirmedOnly,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Footsteps => 1,
            Self::Cloth => 2,
            Self::Props => 3,
            Self::Impacts => 4,
            Self::UnconfirmedOnly => 5,
        }
    }

    #[must_use]
    pub fn matches_row(self, row: &FoleyMarkerRowSummary) -> bool {
        match self {
            Self::All => true,
            Self::Footsteps => row.layer_label_zh.contains("脚步"),
            Self::Cloth => row.layer_label_zh.contains("衣物"),
            Self::Props => row.layer_label_zh.contains("道具"),
            Self::Impacts => row.layer_label_zh.contains("撞击"),
            Self::UnconfirmedOnly => !row.confirmed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformRowSummary {
    pub event_no: u32,
    pub clip_name: String,
    pub src_tc: String,
    pub rec_tc: String,
    pub change_label_zh: String,
    pub aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoleyMarkerRowSummary {
    pub marker_id: u64,
    pub tc: String,
    pub layer_label_zh: String,
    pub ucs_category: String,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlFoleyPanelSnapshot {
    pub doc_title: String,
    pub format_label_zh: String,
    pub filter: MarkerFilterKind,
    pub conform_rows: Vec<ConformRowSummary>,
    pub marker_rows: Vec<FoleyMarkerRowSummary>,
    pub dry_run_ready: bool,
}

impl Default for EdlFoleyPanelSnapshot {
    fn default() -> Self {
        Self {
            doc_title: String::from("未命名场记清单"),
            format_label_zh: String::from("剪辑表"),
            filter: MarkerFilterKind::All,
            conform_rows: Vec::new(),
            marker_rows: Vec::new(),
            dry_run_ready: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdlFoleyPanelAction {
    SetFilter(MarkerFilterKind),
    ConfirmMarker(u64),
    RunDryRunExport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlFoleyBudgetReport {
    pub total_primitives: usize,
    pub budget_limit: usize,
    pub within_budget: bool,
}

#[must_use]
pub fn filtered_markers(snapshot: &EdlFoleyPanelSnapshot) -> Vec<&FoleyMarkerRowSummary> {
    snapshot
        .marker_rows
        .iter()
        .filter(|row| snapshot.filter.matches_row(row))
        .collect()
}

#[must_use]
pub fn aligned_conform_count(snapshot: &EdlFoleyPanelSnapshot) -> usize {
    snapshot
        .conform_rows
        .iter()
        .filter(|row| row.aligned)
        .count()
}

#[must_use]
pub fn unaligned_conform_count(snapshot: &EdlFoleyPanelSnapshot) -> usize {
    snapshot
        .conform_rows
        .iter()
        .filter(|row| !row.aligned)
        .count()
}

#[must_use]
pub fn confirmed_marker_count(snapshot: &EdlFoleyPanelSnapshot) -> usize {
    snapshot
        .marker_rows
        .iter()
        .filter(|row| row.confirmed)
        .count()
}

pub fn apply_edl_foley_action(
    snapshot: &mut EdlFoleyPanelSnapshot,
    action: EdlFoleyPanelAction,
) -> bool {
    match action {
        EdlFoleyPanelAction::SetFilter(filter) => {
            if snapshot.filter == filter {
                return false;
            }
            snapshot.filter = filter;
            true
        }
        EdlFoleyPanelAction::ConfirmMarker(marker_id) => {
            let mut changed = false;
            for row in &mut snapshot.marker_rows {
                if row.marker_id == marker_id && !row.confirmed {
                    row.confirmed = true;
                    changed = true;
                }
            }
            changed
        }
        EdlFoleyPanelAction::RunDryRunExport => {
            let ready = !snapshot.conform_rows.is_empty()
                && snapshot.conform_rows.iter().all(|row| row.aligned)
                && snapshot.marker_rows.iter().all(|row| row.confirmed);
            let changed = snapshot.dry_run_ready != ready;
            snapshot.dry_run_ready = ready;
            changed
        }
    }
}
