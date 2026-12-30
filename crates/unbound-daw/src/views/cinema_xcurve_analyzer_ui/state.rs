use crate::views::cinema_xcurve_analyzer_ui::copy::{
    COPY_DEFAULT_HALL_NAME, COPY_DEFAULT_SCREEN_LABEL, COPY_DEFAULT_STANDARD_LABEL,
};

pub const CINEMA_XCURVE_UI_DRAW2D_BUDGET: usize = 1150;
pub const CINEMA_XCURVE_UI_BAND_COUNT: usize = 31;
pub const MIN_SCREEN_HF_COMP_DB: f32 = -6.0;
pub const MAX_SCREEN_HF_COMP_DB: f32 = 12.0;

pub const THIRD_OCTAVE_CENTERS_HZ: [f32; CINEMA_XCURVE_UI_BAND_COUNT] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0,
    8000.0, 10000.0, 12500.0, 16000.0, 20000.0,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XCurveBandBarVm {
    pub band_index: u8,
    pub center_hz: f32,
    pub target_db: f32,
    pub upper_tol_db: f32,
    pub lower_tol_db: f32,
    pub measured_db: f32,
    pub predicted_db: f32,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CinemaXCurveAnalyzerState {
    pub hall_name: String,
    pub standard_label_zh: String,
    pub screen_kind_label_zh: String,
    pub volume_m3: f32,
    pub screen_hf_comp_db: f32,
    pub bypass_eq: bool,
    pub overall_compliant: bool,
    pub max_abs_error_db: f32,
    pub selected_band: Option<u8>,
    pub bands: Vec<XCurveBandBarVm>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CinemaXCurveUiAction {
    SelectBand(u8),
    AdjustScreenHfCompDb(f32),
    ToggleBypassEq,
    RequestAutoEqSolve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CinemaXCurveRenderStats {
    pub primitive_count: usize,
    pub rendered_bands: usize,
    pub within_budget: bool,
}

impl CinemaXCurveAnalyzerState {
    #[must_use]
    pub fn sample_default() -> Self {
        let mut bands = Vec::with_capacity(CINEMA_XCURVE_UI_BAND_COUNT);
        for (idx, &freq_hz) in THIRD_OCTAVE_CENTERS_HZ.iter().enumerate() {
            let target_db = if freq_hz <= 2000.0 {
                0.0
            } else if freq_hz <= 10000.0 {
                -3.0 * (freq_hz / 2000.0).log2()
            } else {
                -3.0 * (10000.0_f32 / 2000.0).log2() - 6.0 * (freq_hz / 10000.0).log2()
            };
            let tol = if (63.0..=2000.0).contains(&freq_hz) {
                2.5
            } else if freq_hz > 2000.0 {
                3.0
            } else {
                3.5
            };
            let ripple = ((idx as f32) * 0.45).sin() * 1.4;
            let hf_drop = if freq_hz >= 4000.0 {
                -1.8 * (freq_hz / 4000.0).log2()
            } else {
                0.0
            };
            let measured_db = target_db + ripple + hf_drop;
            let predicted_db = target_db + ripple * 0.35;
            let active_err = (predicted_db - target_db).abs();
            bands.push(XCurveBandBarVm {
                band_index: idx as u8,
                center_hz: freq_hz,
                target_db,
                upper_tol_db: target_db + tol,
                lower_tol_db: target_db - tol,
                measured_db,
                predicted_db,
                within_tolerance: active_err <= tol,
            });
        }

        let mut state = Self {
            hall_name: COPY_DEFAULT_HALL_NAME.to_string(),
            standard_label_zh: COPY_DEFAULT_STANDARD_LABEL.to_string(),
            screen_kind_label_zh: COPY_DEFAULT_SCREEN_LABEL.to_string(),
            volume_m3: 1850.0,
            screen_hf_comp_db: 2.0,
            bypass_eq: false,
            overall_compliant: true,
            max_abs_error_db: 0.0,
            selected_band: Some(20),
            bands,
        };
        recompute_compliance(&mut state);
        state
    }
}

impl Default for CinemaXCurveAnalyzerState {
    fn default() -> Self {
        Self::sample_default()
    }
}

fn clamp_comp_db(raw: f32) -> f32 {
    if !raw.is_finite() {
        return 0.0;
    }
    raw.clamp(MIN_SCREEN_HF_COMP_DB, MAX_SCREEN_HF_COMP_DB)
}

fn hf_shelf_weight(freq_hz: f32) -> f32 {
    if !freq_hz.is_finite() || freq_hz <= 2000.0 {
        return 0.0;
    }
    ((freq_hz / 2000.0).log2() / (20000.0_f32 / 2000.0).log2()).clamp(0.0, 1.0)
}

fn recompute_compliance(state: &mut CinemaXCurveAnalyzerState) {
    let mut all_ok = true;
    let mut max_err = 0.0_f32;
    for band in &mut state.bands {
        let active_val = if state.bypass_eq {
            band.measured_db
        } else {
            band.predicted_db
        };
        let within = active_val.is_finite()
            && band.lower_tol_db.is_finite()
            && band.upper_tol_db.is_finite()
            && active_val >= band.lower_tol_db
            && active_val <= band.upper_tol_db;
        band.within_tolerance = within;
        if !within {
            all_ok = false;
        }
        let err = if active_val.is_finite() && band.target_db.is_finite() {
            (active_val - band.target_db).abs()
        } else {
            0.0
        };
        if err > max_err {
            max_err = err;
        }
    }
    state.overall_compliant = all_ok;
    state.max_abs_error_db = max_err;
}

pub fn reduce_cinema_xcurve_action(
    state: &mut CinemaXCurveAnalyzerState,
    action: CinemaXCurveUiAction,
) {
    match action {
        CinemaXCurveUiAction::SelectBand(index) => {
            if usize::from(index) < state.bands.len() {
                state.selected_band = Some(index);
            }
        }
        CinemaXCurveUiAction::AdjustScreenHfCompDb(comp_db) => {
            let clamped = clamp_comp_db(comp_db);
            let delta = clamped - state.screen_hf_comp_db;
            state.screen_hf_comp_db = clamped;
            if delta.is_finite() && delta.abs() > f32::EPSILON {
                for band in &mut state.bands {
                    let weight = hf_shelf_weight(band.center_hz);
                    band.predicted_db += delta * weight;
                }
            }
            recompute_compliance(state);
        }
        CinemaXCurveUiAction::ToggleBypassEq => {
            state.bypass_eq = !state.bypass_eq;
            recompute_compliance(state);
        }
        CinemaXCurveUiAction::RequestAutoEqSolve => {
            state.bypass_eq = false;
            for band in &mut state.bands {
                if band.measured_db.is_finite() && band.target_db.is_finite() {
                    let correction = (band.target_db - band.measured_db).clamp(-9.0, 9.0);
                    band.predicted_db = band.measured_db + correction;
                }
            }
            recompute_compliance(state);
        }
    }
}
