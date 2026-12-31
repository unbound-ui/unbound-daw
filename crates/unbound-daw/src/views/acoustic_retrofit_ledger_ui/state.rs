pub const ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const ACOUSTIC_RETROFIT_MAX_VISIBLE_ROWS: usize = 32;
pub const OCTAVE_BAND_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetrofitLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for RetrofitLedgerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl RetrofitLedgerViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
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

impl Default for AcousticRetrofitLedgerViewState {
    fn default() -> Self {
        Self {
            project_title: String::new(),
            standard_label: String::new(),
            formula_label: String::new(),
            baseline_rt60_s: [2.65, 2.48, 2.38, 2.32, 2.15, 1.88],
            projected_rt60_s: [2.12, 1.98, 1.92, 1.89, 1.72, 1.50],
            target_min_rt60_s: [1.80, 1.70, 1.70, 1.70, 1.50, 1.30],
            target_max_rt60_s: [2.40, 2.20, 2.10, 2.10, 1.90, 1.70],
            baseline_sti: 0.54,
            projected_sti: 0.66,
            total_area_m2: 0.0,
            total_budget_cny: 0.0,
            overall_grade: LedgerGradeBadge::Pass,
            rows: Vec::new(),
        }
    }
}

impl AcousticRetrofitLedgerViewState {
    #[must_use]
    pub fn band_grade(&self, index: usize) -> LedgerGradeBadge {
        if index >= OCTAVE_BAND_COUNT {
            return LedgerGradeBadge::Fail;
        }
        let val = self.projected_rt60_s[index];
        let min_v = self.target_min_rt60_s[index];
        let max_v = self.target_max_rt60_s[index];
        if !val.is_finite() || !min_v.is_finite() || !max_v.is_finite() {
            return LedgerGradeBadge::Fail;
        }
        if val >= min_v && val <= max_v {
            LedgerGradeBadge::Pass
        } else if val >= min_v - 0.15 && val <= max_v + 0.15 {
            LedgerGradeBadge::Marginal
        } else {
            LedgerGradeBadge::Fail
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl RenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
