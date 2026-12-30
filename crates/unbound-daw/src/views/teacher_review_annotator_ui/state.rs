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

impl Default for DeviationStripVm {
    fn default() -> Self {
        Self {
            timing_offset_ms: 0.0,
            pitch_deviation_cents: 0.0,
            dynamics_delta_db: 0.0,
            composite_score_0_100: 100.0,
            timing_in_tolerance: true,
            pitch_in_tolerance: true,
            dynamics_in_tolerance: true,
        }
    }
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

#[derive(Clone, Debug, PartialEq, Default)]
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

impl TeacherReviewAnnotatorVm {
    #[must_use]
    pub fn visible_markers(&self) -> Vec<&AnnotatorMarkerVm> {
        self.markers
            .iter()
            .filter(|marker| !self.only_open || marker.is_open)
            .collect()
    }

    pub fn apply_action(&mut self, action: TeacherAnnotatorAction) -> Option<String> {
        match action {
            TeacherAnnotatorAction::ToggleOnlyOpen(only_open) => {
                self.only_open = only_open;
                None
            }
            TeacherAnnotatorAction::SelectAnnotation(annotation_id) => {
                for marker in &mut self.markers {
                    marker.is_selected = marker.annotation_id == annotation_id;
                }
                self.selected_annotation_id = Some(annotation_id.clone());
                Some(annotation_id)
            }
            TeacherAnnotatorAction::SwitchAuditionMode(mode_index) => {
                self.audition_mode_index = mode_index.min(2);
                None
            }
            TeacherAnnotatorAction::ApplyQuickStamp(stamp) => {
                if self.active_message.is_empty() {
                    self.active_message = stamp.to_string();
                } else {
                    self.active_message.push(' ');
                    self.active_message.push_str(stamp);
                }
                None
            }
            TeacherAnnotatorAction::SetAnnotationResolved {
                annotation_id,
                resolved,
            } => {
                for marker in &mut self.markers {
                    if marker.annotation_id == annotation_id {
                        marker.is_open = !resolved;
                    }
                }
                Some(annotation_id)
            }
            TeacherAnnotatorAction::JumpToMarker(annotation_id) => {
                for marker in &mut self.markers {
                    marker.is_selected = marker.annotation_id == annotation_id;
                }
                self.selected_annotation_id = Some(annotation_id.clone());
                Some(annotation_id)
            }
        }
    }
}
