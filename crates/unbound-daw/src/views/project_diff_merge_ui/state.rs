use crate::views::studio_theme::ssot::DawThemeId;

pub const PROJECT_DIFF_MERGE_MAX_PRIMITIVES: usize = 1300;
pub const MAX_VISIBLE_BRANCHES: usize = 16;
pub const MAX_VISIBLE_DIFF_ROWS: usize = 16;
pub const MAX_VISIBLE_SELECTIVE_TRACKS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffCategoryFilter {
    All,
    Tracks,
    MidiNotes,
    Automation,
    MixerChain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStrategyChoice {
    KeepCurrent,
    TakeIncoming,
    CoexistNewTrack,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BranchNodeVm {
    pub branch_id: u64,
    pub snapshot_id: u64,
    pub branch_name_zh: String,
    pub kind_label_zh: String,
    pub snapshot_label_zh: String,
    pub is_active: bool,
    pub depth_indent: u8,
    pub tag_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemanticDiffRowVm {
    pub row_id: String,
    pub category: DiffCategoryFilter,
    pub track_name: String,
    pub change_kind_zh: String,
    pub left_value_zh: String,
    pub right_value_zh: String,
    pub has_conflict: bool,
    pub selected_strategy: Option<MergeStrategyChoice>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SelectiveTrackRowVm {
    pub track_id: u64,
    pub track_name: String,
    pub import_selected: bool,
    pub mask_midi: bool,
    pub mask_audio: bool,
    pub mask_automation: bool,
    pub mask_mixer: bool,
    pub mask_plugins: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectDiffMergeUiState {
    pub theme_id: DawThemeId,
    pub branches: Vec<BranchNodeVm>,
    pub selected_left_snapshot: Option<u64>,
    pub selected_right_snapshot: Option<u64>,
    pub active_filter: DiffCategoryFilter,
    pub diff_rows: Vec<SemanticDiffRowVm>,
    pub selective_tracks: Vec<SelectiveTrackRowVm>,
    pub unresolved_conflict_count: usize,
}

impl Default for ProjectDiffMergeUiState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            branches: vec![
                BranchNodeVm {
                    branch_id: 1,
                    snapshot_id: 101,
                    branch_name_zh: "编曲版".to_string(),
                    kind_label_zh: "主线".to_string(),
                    snapshot_label_zh: "初始编曲定稿".to_string(),
                    is_active: true,
                    depth_indent: 0,
                    tag_summary_zh: "基线".to_string(),
                },
                BranchNodeVm {
                    branch_id: 2,
                    snapshot_id: 102,
                    branch_name_zh: "电台缩混版".to_string(),
                    kind_label_zh: "缩混".to_string(),
                    snapshot_label_zh: "紧凑人声版".to_string(),
                    is_active: false,
                    depth_indent: 1,
                    tag_summary_zh: "审阅中".to_string(),
                },
            ],
            selected_left_snapshot: Some(101),
            selected_right_snapshot: Some(102),
            active_filter: DiffCategoryFilter::All,
            diff_rows: vec![SemanticDiffRowVm {
                row_id: "track.1.mixer".to_string(),
                category: DiffCategoryFilter::MixerChain,
                track_name: "主唱轨".to_string(),
                change_kind_zh: "增益冲突".to_string(),
                left_value_zh: "-2.0 dB".to_string(),
                right_value_zh: "+1.5 dB".to_string(),
                has_conflict: true,
                selected_strategy: Some(MergeStrategyChoice::KeepCurrent),
            }],
            selective_tracks: vec![SelectiveTrackRowVm {
                track_id: 1,
                track_name: "主唱轨".to_string(),
                import_selected: true,
                mask_midi: true,
                mask_audio: false,
                mask_automation: true,
                mask_mixer: false,
                mask_plugins: false,
            }],
            unresolved_conflict_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectDiffMergeAction {
    SwitchBranch(u64),
    CreateBranchFromSelected,
    CreateSnapshotNow,
    RollbackToSnapshot(u64),
    SetDiffFilter(DiffCategoryFilter),
    SetConflictStrategy {
        row_id: String,
        strategy: MergeStrategyChoice,
    },
    ToggleTrackImportMask {
        track_id: u64,
        mask_slot: u8,
    },
    ExecuteThreeWayMerge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectDiffMergeRenderStats {
    pub total_primitives: usize,
    pub tree_primitives: usize,
    pub diff_table_primitives: usize,
    pub merge_bar_primitives: usize,
}
