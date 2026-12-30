use crate::views::studio_theme::ssot::DawThemeId;

pub const SESSION_REVIEW_PANEL_MAX_PRIMITIVES: usize = 1050;
pub const COLLAB_WORKBENCH_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const MAX_VISIBLE_ANNOTATIONS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionSlotUi {
    SlotA,
    SlotB,
    SlotC,
    DeltaAB,
    DeltaAC,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatusUi {
    Open,
    InProgress,
    Resolved,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReviewAnnotationRowVm {
    pub annotation_id: u64,
    pub bar_beat_text: String,
    pub timecode_text: String,
    pub author_name: String,
    pub category_zh: String,
    pub status: ReviewStatusUi,
    pub body_preview_zh: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbcAuditionBarVm {
    pub active_slot: AuditionSlotUi,
    pub blind_mode_enabled: bool,
    pub loudness_match_enabled: bool,
    pub phase_align_enabled: bool,
    pub slot_labels_zh: [String; 3],
    pub slot_lufs: [f32; 3],
    pub slot_trim_db: [f32; 3],
    pub delta_rms_dbfs: f32,
    pub ab_correlation: f32,
}

impl Default for AbcAuditionBarVm {
    fn default() -> Self {
        Self {
            active_slot: AuditionSlotUi::SlotA,
            blind_mode_enabled: false,
            loudness_match_enabled: true,
            phase_align_enabled: true,
            slot_labels_zh: [
                "编曲版".to_string(),
                "电台缩混版".to_string(),
                "器乐伴奏版".to_string(),
            ],
            slot_lufs: [-14.2, -14.1, -14.3],
            slot_trim_db: [0.0, 1.8, -0.6],
            delta_rms_dbfs: -38.4,
            ab_correlation: 0.94,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionReviewPanelState {
    pub theme_id: DawThemeId,
    pub audition: AbcAuditionBarVm,
    pub status_filter: Option<ReviewStatusUi>,
    pub annotations: Vec<ReviewAnnotationRowVm>,
    pub open_count: usize,
    pub in_progress_count: usize,
    pub resolved_count: usize,
}

impl Default for SessionReviewPanelState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            audition: AbcAuditionBarVm::default(),
            status_filter: None,
            annotations: vec![ReviewAnnotationRowVm {
                annotation_id: 1,
                bar_beat_text: "9.1.000".to_string(),
                timecode_text: "00:16.000".to_string(),
                author_name: "混音师".to_string(),
                category_zh: "人声".to_string(),
                status: ReviewStatusUi::Open,
                body_preview_zh: "副歌主唱 3 kHz 可略微提升清晰度".to_string(),
                selected: true,
            }],
            open_count: 1,
            in_progress_count: 0,
            resolved_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionReviewPanelAction {
    SelectAuditionSlot(AuditionSlotUi),
    ToggleBlindMode,
    ToggleLoudnessMatch,
    TogglePhaseAlign,
    JumpToAnnotation(u64),
    CycleAnnotationStatus(u64),
    AddAnnotationAtPlayhead,
    SetStatusFilter(Option<ReviewStatusUi>),
    ExportChecklistMarkdown,
    ExportChecklistJson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionReviewRenderStats {
    pub total_primitives: usize,
    pub audition_bar_primitives: usize,
    pub annotation_list_primitives: usize,
    pub summary_primitives: usize,
}
