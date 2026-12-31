use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::Draw2dCommand;

pub const LPBF_LEDGER_MAX_DRAW2D_OPS: usize = 950;
pub const LPBF_MONITOR_MAX_DRAW2D_OPS: usize = 1150;
pub const LPBF_COMBINED_MAX_DRAW2D_OPS: usize = 2100;
pub const LPBF_HOST_DRAW2D_LIMIT: usize = 2400;
pub const LPBF_MAX_TREND_LAYERS: usize = 48;
pub const LPBF_MAX_VISIBLE_INCIDENTS: usize = 8;

pub type StudioThemeKind = DawThemeId;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ViewportRect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpbfLayerDispositionView {
    PassNominal,
    HoldForCtInspection,
    AutoPausedRecoaterFault,
    ScrapLayerExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpbfDefectCategoryView {
    KeyholePorosityCluster,
    LackOfFusionZone,
    ExcessiveSpatterPlume,
    RecoaterBladeImpact,
    ArgonShieldDrop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpbfDensityBarPoint {
    pub layer_index: u32,
    pub estimated_density_pct: f32,
    pub disposition: LpbfLayerDispositionView,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpbfIncidentRowView {
    pub incident_seq: u32,
    pub layer_index: u32,
    pub category: LpbfDefectCategoryView,
    pub severity_score: u8,
    pub peak_keyhole_ratio: f32,
    pub spatter_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LpbfLedgerViewState {
    pub build_job_label: String,
    pub total_layers_recorded: u32,
    pub pass_layers: u32,
    pub hold_layers: u32,
    pub paused_or_scrap_layers: u32,
    pub mean_estimated_density_pct: f32,
    pub min_estimated_density_pct: f32,
    pub density_pass_threshold_pct: f32,
    pub overall_release_approved: bool,
    pub chain_verified: bool,
    pub selected_layer_index: Option<u32>,
    pub head_chain_digest_hex: String,
    pub recent_layers: Vec<LpbfDensityBarPoint>,
    pub incidents: Vec<LpbfIncidentRowView>,
}

#[derive(Debug, Clone)]
pub struct LpbfLedgerRenderOutput {
    pub commands: Vec<Draw2dCommand>,
    pub op_count: usize,
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn sanitize_origin(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

pub fn sanitize_pct(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        fallback
    }
}

pub fn sanitize_ratio(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}
