use super::copy::{COPY_DEFAULT_DEFECT, COPY_DEFAULT_EQUIPMENT, COPY_DEFAULT_SUBSTATION};

pub const W4_MAX_PRIMITIVES: usize = 1150;
pub const UI_PRPD_PHASE_BINS: usize = 72;
pub const UI_PRPD_CHARGE_BINS: usize = 32;
pub const UI_PRPD_CELL_COUNT: usize = UI_PRPD_PHASE_BINS * UI_PRPD_CHARGE_BINS;

pub const KEY_PD_PRPD_ROOT: u64 = 0x5044_5052_5044_0001;
pub const KEY_PD_PRPD_CANVAS: u64 = 0x5044_5052_5044_0002;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdPrpdOverlayMode {
    PrpdDensity,
    PhaseEnvelope,
    DualHalfCycleCompare,
}

impl PdPrpdOverlayMode {
    pub const ALL: [Self; 3] = [
        Self::PrpdDensity,
        Self::PhaseEnvelope,
        Self::DualHalfCycleCompare,
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdPrpdViewState {
    pub equipment_title_zh: String,
    pub substation_zh: String,
    pub grid_freq_hz: u16,
    pub overlay_mode: PdPrpdOverlayMode,
    pub peak_charge_pc: f32,
    pub pulse_rate_pps: f32,
    pub noise_floor_pc: f32,
    pub positive_peak_pc: f32,
    pub negative_peak_pc: f32,
    pub predicted_defect_zh: String,
    pub confidence_pct: f32,
    pub source_pos_m: [f32; 3],
    pub residual_rmse_m: f32,
    pub sensor_positions_m: [[f32; 3]; 4],
    pub prpd_cells: [u32; UI_PRPD_CELL_COUNT],
    pub selected_phase_bin: Option<u8>,
}

impl Default for PdPrpdViewState {
    fn default() -> Self {
        Self::sample_showcase()
    }
}

impl PdPrpdViewState {
    #[must_use]
    pub fn sample_showcase() -> Self {
        let mut prpd_cells = [0_u32; UI_PRPD_CELL_COUNT];
        for p in 0..UI_PRPD_PHASE_BINS {
            let phase_deg = p as f32 * 5.0 + 2.5;
            let pos_dist = (phase_deg - 62.0) / 28.0;
            let neg_dist = (phase_deg - 242.0) / 26.0;
            let pos_env = (-0.5 * pos_dist * pos_dist).exp();
            let neg_env = (-0.5 * neg_dist * neg_dist).exp() * 0.88;
            let floor_env = 0.08 * (1.0 + (phase_deg * std::f32::consts::PI / 180.0).sin().abs());
            let env = pos_env.max(neg_env);

            for c in 0..UI_PRPD_CHARGE_BINS {
                let charge_norm = c as f32 / (UI_PRPD_CHARGE_BINS - 1) as f32;
                let band_center = 0.14 + env * 0.72;
                let band_sigma = 0.10 + env * 0.14;
                let d = (charge_norm - band_center) / band_sigma;
                let cluster_density = env * (-0.5 * d * d).exp() * 48.0;
                let noise_center = 0.08;
                let nd = (charge_norm - noise_center) / 0.07;
                let noise_density = floor_env * (-0.5 * nd * nd).exp() * 14.0;
                let val = (cluster_density + noise_density).round();
                if val >= 2.0 {
                    prpd_cells[c * UI_PRPD_PHASE_BINS + p] = val as u32;
                }
            }
        }

        Self {
            equipment_title_zh: COPY_DEFAULT_EQUIPMENT.to_string(),
            substation_zh: COPY_DEFAULT_SUBSTATION.to_string(),
            grid_freq_hz: 50,
            overlay_mode: PdPrpdOverlayMode::PrpdDensity,
            peak_charge_pc: 428.5,
            pulse_rate_pps: 186.4,
            noise_floor_pc: 18.2,
            positive_peak_pc: 428.5,
            negative_peak_pc: 374.0,
            predicted_defect_zh: COPY_DEFAULT_DEFECT.to_string(),
            confidence_pct: 94.2,
            source_pos_m: [1.35, 0.92, 1.48],
            residual_rmse_m: 0.032,
            sensor_positions_m: [
                [0.15, 0.18, 0.65],
                [2.85, 0.22, 1.95],
                [2.80, 2.25, 0.90],
                [0.20, 2.20, 2.15],
            ],
            prpd_cells,
            selected_phase_bin: Some(12),
        }
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut clean = self.clone();
        if clean.equipment_title_zh.trim().is_empty() {
            clean.equipment_title_zh = COPY_DEFAULT_EQUIPMENT.to_string();
        }
        if clean.substation_zh.trim().is_empty() {
            clean.substation_zh = COPY_DEFAULT_SUBSTATION.to_string();
        }
        if clean.predicted_defect_zh.trim().is_empty() {
            clean.predicted_defect_zh = COPY_DEFAULT_DEFECT.to_string();
        }
        clean.grid_freq_hz = if clean.grid_freq_hz == 60 { 60 } else { 50 };
        clean.peak_charge_pc = finite_non_neg(clean.peak_charge_pc);
        clean.pulse_rate_pps = finite_non_neg(clean.pulse_rate_pps);
        clean.noise_floor_pc = finite_non_neg(clean.noise_floor_pc);
        clean.positive_peak_pc = finite_non_neg(clean.positive_peak_pc);
        clean.negative_peak_pc = finite_non_neg(clean.negative_peak_pc);
        clean.confidence_pct = if clean.confidence_pct.is_finite() {
            clean.confidence_pct.clamp(0.0, 100.0)
        } else {
            0.0
        };
        clean.residual_rmse_m = finite_non_neg(clean.residual_rmse_m);
        for axis in &mut clean.source_pos_m {
            if !axis.is_finite() {
                *axis = 0.0;
            }
        }
        for sensor in &mut clean.sensor_positions_m {
            for axis in sensor.iter_mut() {
                if !axis.is_finite() {
                    *axis = 0.0;
                }
            }
        }
        clean.selected_phase_bin = clean
            .selected_phase_bin
            .map(|b| b.min((UI_PRPD_PHASE_BINS - 1) as u8));
        clean
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PdPrpdAction {
    SetOverlayMode(PdPrpdOverlayMode),
    SelectPhaseBin(u8),
    ClearPhaseSelection,
    RequestRecalibration,
}

pub fn apply_pd_prpd_action(state: &mut PdPrpdViewState, action: PdPrpdAction) -> bool {
    match action {
        PdPrpdAction::SetOverlayMode(mode) => {
            if state.overlay_mode == mode {
                false
            } else {
                state.overlay_mode = mode;
                true
            }
        }
        PdPrpdAction::SelectPhaseBin(bin) => {
            let clamped = bin.min((UI_PRPD_PHASE_BINS - 1) as u8);
            if state.selected_phase_bin == Some(clamped) {
                false
            } else {
                state.selected_phase_bin = Some(clamped);
                true
            }
        }
        PdPrpdAction::ClearPhaseSelection => {
            if state.selected_phase_bin.is_none() {
                false
            } else {
                state.selected_phase_bin = None;
                true
            }
        }
        PdPrpdAction::RequestRecalibration => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdPrpdRenderStats {
    pub chrome_primitives: usize,
    pub heatmap_primitives: usize,
    pub radar_primitives: usize,
    pub total_primitives: usize,
    pub within_budget: bool,
}

fn finite_non_neg(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
