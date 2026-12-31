use crate::views::studio_theme::DawThemeId;

pub const BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS: usize = 1150;
pub const MAX_RA_AF_POINTS: usize = 320;
pub const MAX_B_VALUE_POINTS: usize = 48;
pub const MAX_CABLE_PINS: usize = 48;
pub const MAX_SENSOR_MARKERS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrackFailureModeVm {
    Tensile,
    Mixed,
    Shear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrackMapViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for CrackMapViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaAfPointVm {
    pub ra_ms_per_v: f32,
    pub af_khz: f32,
    pub mode: CrackFailureModeVm,
    pub is_wire_break: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BValueTrendPointVm {
    pub norm_x: f32,
    pub b_value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CableBreakPinVm {
    pub norm_pos: f32,
    pub energy_norm: f32,
    pub is_wire_break: bool,
}

pub struct CrackMapViewState {
    pub theme_id: DawThemeId,
    pub selected_member: String,
    pub b_value: f64,
    pub tensile_ratio: f64,
    pub shear_ratio: f64,
    pub wire_break_count: usize,
    pub point_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CrackMapDetailData {
    pub cable_length_m: f32,
    pub ra_af_points: Vec<RaAfPointVm>,
    pub b_value_trend: Vec<BValueTrendPointVm>,
    pub cable_pins: Vec<CableBreakPinVm>,
    pub sensor_positions_norm: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrackMapRenderStats {
    pub total_commands: usize,
    pub points_rendered: usize,
    pub trend_points_rendered: usize,
    pub cable_pins_rendered: usize,
    pub within_budget: bool,
}

pub fn sanitize_finite_f32(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_unit_f32(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn sanitize_ratio_f64(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn sanitize_b_value(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 4.0)
    } else {
        0.0
    }
}

pub fn build_default_detail_from_state(state: &CrackMapViewState) -> CrackMapDetailData {
    let target_points = state.point_count.min(MAX_RA_AF_POINTS);
    if target_points == 0 {
        return CrackMapDetailData {
            cable_length_m: 100.0,
            ra_af_points: Vec::new(),
            b_value_trend: Vec::new(),
            cable_pins: Vec::new(),
            sensor_positions_norm: vec![0.05, 0.23, 0.41, 0.59, 0.77, 0.95],
        };
    }

    let tensile_ratio = sanitize_ratio_f64(state.tensile_ratio) as f32;
    let shear_ratio = sanitize_ratio_f64(state.shear_ratio) as f32;
    let wire_target = state.wire_break_count.min(target_points);

    let mut ra_af_points = Vec::with_capacity(target_points);
    for idx in 0..target_points {
        let u = ((idx * 37 + 13) % 100) as f32 / 100.0;
        let v = ((idx * 61 + 29) % 100) as f32 / 100.0;
        let slot = (idx as f32 + 0.5) / (target_points as f32);
        let is_wire_break = idx < wire_target;
        let mode = if slot < tensile_ratio {
            CrackFailureModeVm::Tensile
        } else if slot > 1.0 - shear_ratio {
            CrackFailureModeVm::Shear
        } else {
            CrackFailureModeVm::Mixed
        };
        let (ra_ms_per_v, af_khz) = match mode {
            CrackFailureModeVm::Tensile => (0.3 + u * 3.4, 240.0 + v * 480.0 + u * 160.0),
            CrackFailureModeVm::Mixed => (1.8 + u * 3.8, 120.0 + u * 320.0 + v * 80.0),
            CrackFailureModeVm::Shear => (3.6 + u * 4.0, 40.0 + v * 210.0),
        };
        ra_af_points.push(RaAfPointVm {
            ra_ms_per_v: ra_ms_per_v.clamp(0.1, 7.9),
            af_khz: af_khz.clamp(20.0, 780.0),
            mode,
            is_wire_break,
        });
    }

    let trend_len = 24usize;
    let end_b = sanitize_b_value(state.b_value) as f32;
    let start_b = (end_b + 0.58).clamp(0.8, 2.35);
    let mut b_value_trend = Vec::with_capacity(trend_len);
    for idx in 0..trend_len {
        let t = idx as f32 / (trend_len.saturating_sub(1).max(1) as f32);
        let ripple = ((t * std::f32::consts::PI * 5.0).sin()) * 0.08;
        let b_val = (start_b + (end_b - start_b) * t + ripple).clamp(0.65, 2.35);
        b_value_trend.push(BValueTrendPointVm {
            norm_x: t,
            b_value: b_val,
        });
    }

    let pin_count = (target_points / 8).clamp(4, MAX_CABLE_PINS.min(24));
    let mut cable_pins = Vec::with_capacity(pin_count);
    for idx in 0..pin_count {
        let norm_pos = 0.08 + ((idx * 29 + 7) % 84) as f32 / 100.0;
        let is_wire_break = idx < wire_target;
        let energy_norm = if is_wire_break {
            0.78 + ((idx * 17) % 20) as f32 / 100.0
        } else {
            0.24 + ((idx * 23) % 45) as f32 / 100.0
        };
        cable_pins.push(CableBreakPinVm {
            norm_pos,
            energy_norm: energy_norm.clamp(0.15, 1.0),
            is_wire_break,
        });
    }

    CrackMapDetailData {
        cable_length_m: 100.0,
        ra_af_points,
        b_value_trend,
        cable_pins,
        sensor_positions_norm: vec![0.05, 0.23, 0.41, 0.59, 0.77, 0.95],
    }
}
