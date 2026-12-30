pub const MAX_AD_CAPTION_UI_PRIMITIVES: usize = 1150;
pub const MAX_VISIBLE_CAPTION_ROWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionFilterMode {
    #[default]
    All,
    AudioDescriptionOnly,
    SdhOnly,
    IssuesOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionRowSeverity {
    Compliant,
    Warning,
    Violation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptionTimelineRowView {
    pub cue_id: u64,
    pub timecode_label: String,
    pub tag_label_zh: String,
    pub speaker_label_zh: String,
    pub text_preview: String,
    pub cps_value: f32,
    pub severity: CaptionRowSeverity,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdCaptionViewState {
    pub filter_mode: CaptionFilterMode,
    pub compliant_count: usize,
    pub total_count: usize,
    pub peak_cps: f32,
    pub ad_ducking_enabled: bool,
    pub selected_cue_id: Option<u64>,
    pub rows: Vec<CaptionTimelineRowView>,
}

impl Default for AdCaptionViewState {
    fn default() -> Self {
        Self {
            filter_mode: CaptionFilterMode::All,
            compliant_count: 0,
            total_count: 0,
            peak_cps: 0.0,
            ad_ducking_enabled: false,
            selected_cue_id: None,
            rows: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdCaptionViewAction {
    SetFilter(CaptionFilterMode),
    SelectCue(u64),
    ToggleAdDucking,
    RequestExportWebVtt,
    RequestExportSrt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdCaptionRenderReport {
    pub primitive_count: usize,
    pub visible_rows: usize,
    pub within_budget: bool,
}

pub fn reduce_ad_caption_action(state: &mut AdCaptionViewState, action: AdCaptionViewAction) {
    match action {
        AdCaptionViewAction::SetFilter(mode) => {
            state.filter_mode = mode;
        }
        AdCaptionViewAction::SelectCue(cue_id) => {
            state.selected_cue_id = Some(cue_id);
            for row in &mut state.rows {
                row.selected = row.cue_id == cue_id;
            }
        }
        AdCaptionViewAction::ToggleAdDucking => {
            state.ad_ducking_enabled = !state.ad_ducking_enabled;
        }
        AdCaptionViewAction::RequestExportWebVtt | AdCaptionViewAction::RequestExportSrt => {}
    }
}

pub fn row_matches_filter(row: &CaptionTimelineRowView, mode: CaptionFilterMode) -> bool {
    match mode {
        CaptionFilterMode::All => true,
        CaptionFilterMode::AudioDescriptionOnly => {
            row.tag_label_zh.contains("口述")
                || row.tag_label_zh.contains("旁白")
                || row.tag_label_zh.contains("AD")
        }
        CaptionFilterMode::SdhOnly => {
            row.tag_label_zh.contains("字幕")
                || row.tag_label_zh.contains("声效")
                || row.tag_label_zh.contains("音乐")
                || row.tag_label_zh.contains("说话人")
                || row.tag_label_zh.contains("SDH")
        }
        CaptionFilterMode::IssuesOnly => row.severity != CaptionRowSeverity::Compliant,
    }
}

pub fn visible_caption_rows(state: &AdCaptionViewState) -> Vec<&CaptionTimelineRowView> {
    state
        .rows
        .iter()
        .filter(|row| row_matches_filter(row, state.filter_mode))
        .take(MAX_VISIBLE_CAPTION_ROWS)
        .collect()
}
