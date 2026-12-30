pub const INTERCOM_KEYPANEL_UI_MAX_PRIMITIVES: usize = 1150;
pub const MAX_KEYPANEL_BUTTONS: usize = 24;
pub const MAX_PARTYLINE_LABELS: usize = 16;
pub const MAX_MATRIX_DIM: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct KeypanelButtonVm {
    pub key_index: u8,
    pub label: String,
    pub is_partyline: bool,
    pub talk_active: bool,
    pub listen_active: bool,
    pub latched: bool,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixCellVm {
    pub row_idx: usize,
    pub col_idx: usize,
    pub active: bool,
    pub mix_minus_excluded: bool,
    pub gain_norm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntercomKeypanelMatrixViewModel {
    pub production_title: String,
    pub active_talk_count: usize,
    pub partyline_labels: Vec<String>,
    pub key_buttons: Vec<KeypanelButtonVm>,
    pub matrix_dim: usize,
    pub matrix_cells: Vec<MatrixCellVm>,
    pub loop_warning: bool,
    pub selected_key_index: Option<u8>,
}

impl Default for IntercomKeypanelMatrixViewModel {
    fn default() -> Self {
        Self {
            production_title: String::new(),
            active_talk_count: 0,
            partyline_labels: Vec::new(),
            key_buttons: Vec::new(),
            matrix_dim: 0,
            matrix_cells: Vec::new(),
            loop_warning: false,
            selected_key_index: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntercomKeypanelRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub rendered_keys: usize,
    pub rendered_cells: usize,
}

#[must_use]
pub fn sanitize_extent(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 1.0 {
        value
    } else {
        fallback
    }
}

#[must_use]
pub fn clamp_norm(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn effective_matrix_dim(vm: &IntercomKeypanelMatrixViewModel) -> usize {
    vm.matrix_dim.min(MAX_MATRIX_DIM)
}

#[must_use]
pub fn is_key_selected(vm: &IntercomKeypanelMatrixViewModel, key_index: u8) -> bool {
    vm.selected_key_index == Some(key_index)
}
