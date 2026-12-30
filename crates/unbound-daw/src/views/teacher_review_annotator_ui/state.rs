use unbound_ui::widgets::Draw2dCommand;

pub const RATIO_DENOMINATOR: f32 = 10_000.0;
pub const MAX_TIMING_OFFSET_MS: f32 = 500.0;
pub const MAX_PITCH_DEVIATION_CENTS: f32 = 1200.0;
pub const MAX_DYNAMICS_DELTA_DB: f32 = 48.0;
pub const MAX_COMPOSITE_SCORE: f32 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub struct DeviationStripVm {
    pub timing_offset_ms: f32,
    pub pitch_deviation_cents: f32,
    pub dynamics_delta_db: f32,
    pub composite_score_0_100: f32,
    pub timing_in_tolerance: bool,
    pub pitch_in_tolerance: bool,
    pub dynamics_in_tolerance: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnotatorMarkerVm {
    pub annotation_id: String,
    pub position_ratio: u16,
    pub span_ratio: u16,
    pub category_label: String,
    pub is_open: bool,
    pub is_selected: bool,
    pub reply_count: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TeacherReviewAnnotatorVm {
    pub only_open: bool,
    pub selected_annotation_id: Option<String>,
    pub audition_mode_index: u8,
    pub markers: Vec<AnnotatorMarkerVm>,
    pub deviation: DeviationStripVm,
    pub active_message: String,
    pub active_reply_lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TeacherAnnotatorAction {
    ToggleOnlyOpen(bool),
    SelectAnnotation(String),
    SwitchAuditionMode(u8),
    ApplyQuickStamp(&'static str),
    SetAnnotationResolved {
        annotation_id: String,
        resolved: bool,
    },
    JumpToMarker(String),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Draw2dBatch {
    pub commands: Vec<Draw2dCommand>,
}

#[must_use]
pub fn clamp_bipolar(value: f32, limit: f32) -> f32 {
    if !value.is_finite() || !limit.is_finite() || limit <= 0.0 {
        return 0.0;
    }
    value.clamp(-limit, limit)
}

#[must_use]
pub fn bipolar_norm(value: f32, limit: f32) -> f32 {
    if !limit.is_finite() || limit <= 0.0 {
        return 0.0;
    }
    clamp_bipolar(value, limit) / limit
}

#[must_use]
pub fn clamp_score(score: f32) -> f32 {
    if !score.is_finite() {
        return 0.0;
    }
    score.clamp(0.0, MAX_COMPOSITE_SCORE)
}

#[must_use]
pub fn ratio_to_unit(ratio: u16) -> f32 {
    (f32::from(ratio.min(10_000))) / RATIO_DENOMINATOR
}

#[must_use]
pub fn visible_markers<'a>(vm: &'a TeacherReviewAnnotatorVm) -> Vec<&'a AnnotatorMarkerVm> {
    vm.markers
        .iter()
        .filter(|marker| !vm.only_open || marker.is_open)
        .collect()
}

#[must_use]
pub fn active_marker<'a>(vm: &'a TeacherReviewAnnotatorVm) -> Option<&'a AnnotatorMarkerVm> {
    if let Some(selected_id) = vm.selected_annotation_id.as_deref() {
        if let Some(found) = vm
            .markers
            .iter()
            .find(|marker| marker.annotation_id == selected_id)
        {
            return Some(found);
        }
    }
    vm.markers.iter().find(|marker| marker.is_selected)
}
