pub const ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_RENDER_ROWS: usize = 32;
pub const OCTAVE_BAND_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetrofitLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerGradeBadge {
    Pass,
    Marginal,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetrofitPatchRowVm {
    pub patch_id: u32,
    pub surface_label: String,
    pub material_label: String,
    pub area_m2: f32,
    pub subtotal_cny: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticRetrofitLedgerViewState {
    pub project_title: String,
    pub standard_label: String,
    pub formula_label: String,
    pub baseline_rt60_s: [f32; OCTAVE_BAND_COUNT],
    pub projected_rt60_s: [f32; OCTAVE_BAND_COUNT],
    pub target_min_rt60_s: [f32; OCTAVE_BAND_COUNT],
    pub target_max_rt60_s: [f32; OCTAVE_BAND_COUNT],
    pub baseline_sti: f32,
    pub projected_sti: f32,
    pub total_area_m2: f32,
    pub total_budget_cny: f32,
    pub overall_grade: LedgerGradeBadge,
    pub rows: Vec<RetrofitPatchRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_positive(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn evaluate_band_grade(value: f32, min_val: f32, max_val: f32) -> LedgerGradeBadge {
    let v = sanitize_positive(value);
    let lo = sanitize_positive(min_val);
    let hi = sanitize_positive(max_val).max(lo);
    let margin = ((hi - lo) * 0.25).max(0.10);
    if v >= lo && v <= hi {
        LedgerGradeBadge::Pass
    } else if v >= (lo - margin).max(0.0) && v <= hi + margin {
        LedgerGradeBadge::Marginal
    } else {
        LedgerGradeBadge::Fail
    }
}
